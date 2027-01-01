//! Temporary local playtest points. Use the registered simulation rows.
use super::*;
use ambition_platformer2d::{
    platformer::lifecycle::{self, LiveRoomInstance},
    rollback::{
        self, Rollback, RollbackSessionOwnership, RollbackTimelineContract, ResourceSnapshot, ResourceSnapshotRows, RoomSnapshot,
        RoomSnapshotRows,
    },
    time::{ClockState, GameplayElapsed, SimTick, WorldTime},
};
use std::collections::VecDeque;

#[derive(PartialEq)]
struct Scope {
    root: Entity,
    room: LiveRoomInstance,
    session: Entity,
    reload: u32,
    contract: Option<RollbackTimelineContract>,
}

struct Point {
    state: RoomSnapshot,
    tick: SimTick,
    time: WorldTime,
    clock: ClockState,
    elapsed: GameplayElapsed,
    /// All that a rewind restores beside the entities: the day, a hit stop,
    /// the encounters, the save data of the session.
    resources: ResourceSnapshot,
}

enum Request {
    Save,
    Retry,
    Rewind,
}

#[derive(Resource, Default)]
pub(super) struct Playtest {
    scope: Option<Scope>,
    saved: Option<Point>,
    recent: VecDeque<Point>,
    record: bool,
    request: Option<Request>,
    status: String,
}

pub(super) fn local(owner: Option<&RollbackSessionOwnership>) -> bool {
    matches!(
        owner,
        None | Some(RollbackSessionOwnership::LocalSyncTest {
            settings: rollback::SyncTestSettings { players: 1, .. },
            owner: rollback::SyncTestOwner::LocalMaintainer
        })
    )
}

impl Playtest {
    /// The points that can be taken back to, over the tools of the panel.
    pub(super) fn quick(&mut self, ui: &mut egui::Ui) {
        if self.saved.is_none() && self.recent.is_empty() { return; }
        ui.horizontal(|ui| {
            for (name, point, request) in [("Retry", self.saved.as_ref(), Request::Retry), ("Rewind", self.recent.back(), Request::Rewind)] {
                let Some(point) = point else { continue };
                if ui.button(format!("{name} tick {}", point.tick.0)).clicked() { self.request = Some(request); }
            }
            ui.weak(&self.status);
        });
    }

    pub(super) fn panel(&mut self, ui: &mut egui::Ui) {
        ui.weak("Puts back the room, the clock and the story. Files and effects outside the game stay.");
        ui.horizontal(|ui| {
            if ui.button("Set checkpoint").clicked() {
                self.request = Some(Request::Save);
            }
            if let Some(p) = &self.saved {
                ui.weak(format!("Retry tick {} is at the top of the panel.", p.tick.0));
            }
        });
        ui.checkbox(&mut self.record, "Keep 12 snapshots at 30-tick intervals");
        if self.scope.is_some() && ui.button("Clear playtest points").clicked() {
            *self = Self::default();
        }
        ui.label(&self.status);
    }
}

fn scope(world: &mut World) -> Option<Scope> {
    if !local(world.get_resource())
        || (rollback::session_is_active(world) && !rollback::locally_rebasable_timeline(world))
    {
        return None;
    }
    let (root, &room) = world
        .query::<(Entity, &LiveRoomInstance)>()
        .single(world)
        .ok()?;
    Some(Scope {
        root,
        room,
        session: lifecycle::session_world_entity(world)?,
        reload: world
            .get_resource::<ambition_platformer2d::dev_tools::WorldSourceHotReload>()
            .map_or(0, |r| r.applied_count),
        contract: world
            .get_resource::<rollback::ActiveRollbackAuthority>()
            .map(|a| a.contract().clone()),
    })
}

fn population(world: &mut World, room: LiveRoomInstance) -> Vec<Entity> {
    let mut members = world
        .query_filtered::<Entity, With<Rollback>>()
        .iter(world)
        .collect::<Vec<_>>();
    if !rollback::session_is_active(world) {
        members.extend(lifecycle::room_scope_members(world, room));
    }
    members.sort();
    members.dedup();
    members
}

fn capture(world: &mut World, scope: &Scope) -> Option<Point> {
    let mut members = population(world, scope.room);
    for root in [scope.root, scope.session] {
        if !members.contains(&root) {
            members.push(root);
        }
    }
    Some(Point {
        tick: *world.get_resource()?,
        time: *world.get_resource()?,
        clock: *world.get_resource()?,
        elapsed: *lifecycle::session_world_component(world)?,
        resources: world.get_resource::<ResourceSnapshotRows>()?.save(world),
        state: world
            .get_resource::<RoomSnapshotRows>()?
            .save(world, &members),
    })
}

fn restore(world: &mut World, room: LiveRoomInstance, point: &mut Point) {
    let now = population(world, room);
    let active = rollback::session_is_active(world);
    rollback::rebase_local_timeline_onto_published_content(world);
    let recreated = world.resource_scope(|world, rows: Mut<RoomSnapshotRows>| {
        rows.restore(world, &mut point.state, &now).recreated
    });
    if active {
        for (_, again) in &recreated {
            world.entity_mut(*again).insert(Rollback);
        }
    }
    world.resource_scope(|world, rows: Mut<ResourceSnapshotRows>| {
        rows.restore(world, &point.resources, &recreated.into_iter().collect());
    });
    world.insert_resource(point.tick);
    world.insert_resource(point.time);
    world.insert_resource(point.clock);
    if let Some(mut elapsed) = lifecycle::session_world_component_mut::<GameplayElapsed>(world) {
        *elapsed = point.elapsed;
    }
}

pub(super) fn active(p: Res<Playtest>) -> bool {
    p.record || p.request.is_some() || p.scope.is_some()
}

pub(super) fn update(world: &mut World) {
    world.resource_scope(|world, mut test: Mut<Playtest>| {
        let current = scope(world);
        if current.is_none() || (test.scope.is_some() && test.scope != current) {
            *test = Playtest {
                status: "Points cleared. Use one local room and set a new checkpoint after reload."
                    .into(),
                ..default()
            };
            return;
        }
        let scope = current.unwrap();
        let request = test.request.take();
        let tick = world.get_resource::<SimTick>().map_or(0, |t| t.0);
        let due = test.record
            && test
                .recent
                .back()
                .is_none_or(|p| tick.saturating_sub(p.tick.0) >= 30);
        match request {
            Some(Request::Retry | Request::Rewind) => {
                let mut point = match request {
                    Some(Request::Retry) => test.saved.take(),
                    _ => test.recent.pop_back(),
                };
                if let Some(p) = &mut point {
                    restore(world, scope.room, p);
                    test.recent.retain(|old| old.tick.0 < p.tick.0);
                    test.status = format!("Restored tick {}.", p.tick.0);
                    if matches!(request, Some(Request::Retry)) {
                        test.saved = point;
                    }
                }
            }
            _ if request.is_some() || due => {
                if let Some(point) = capture(world, &scope) {
                    if request.is_some() {
                        test.saved = Some(point);
                        test.status = format!("Checkpoint at tick {tick}.");
                    } else {
                        if test.recent.len() == 12 {
                            test.recent.pop_front();
                        }
                        test.recent.push_back(point);
                    }
                } else {
                    test.record = false;
                    test.status = "Wait for simulation startup.".into();
                }
            }
            _ => {}
        }
        test.scope = Some(scope);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AmbitionSim, Platformer2dSimHarness, TimestepMode};

    #[test]
    fn retry_replays_from_the_same_body_and_tick() {
        let mut sim =
            Platformer2dSimHarness::new_with_timestep(TimestepMode::fixed_60hz()).unwrap();
        sim.step_n(default(), 3);
        let world = sim.world_mut();
        world.insert_resource(Playtest {
            request: Some(Request::Save),
            ..default()
        });
        update(world);
        let test = world.resource::<Playtest>();
        assert!(test.saved.is_some(), "{}", test.status);
        let position = |world: &mut World| {
            world.query_filtered::<&ae::BodyKinematics,With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>().single(world).unwrap().pos
        };
        let tick = world.resource::<SimTick>().0;
        let before = position(world);
        for _ in 0..2 {
            sim.step_n(
                crate::AgentAction {
                    move_x: 1.,
                    ..default()
                },
                8,
            );
            assert_ne!(position(sim.world_mut()), before);
            let world = sim.world_mut();
            world.resource_mut::<Playtest>().request = Some(Request::Retry);
            update(world);
            assert_eq!(world.resource::<SimTick>().0, tick);
            assert_eq!(position(world), before);
        }
    }

    /// A retry makes an opponent that is gone again, once, where it was. What
    /// the checkpoint was taken in ends with a reload of the map.
    #[test]
    fn retry_brings_an_opponent_back_and_a_reload_ends_the_point() {
        use ambition_platformer2d::{dev_tools::WorldSourceHotReload, platformer::markers::PrimaryPlayer};
        let mut sim = Platformer2dSimHarness::new_with_options(
            crate::Platformer2dSimHarnessOptions::default().with_timestep(TimestepMode::fixed_60hz()).with_required_start_room("intro_high_meadow"),
        ).unwrap();
        sim.step_n(default(), 30);
        let bodies = |world: &mut World| {
            let mut all: Vec<_> = world.query_filtered::<(Entity, &ae::BodyKinematics), Without<PrimaryPlayer>>()
                .iter(world).map(|(entity, body)| (body.pos, entity)).collect();
            all.sort_by(|a, b| (a.0.x, a.0.y).partial_cmp(&(b.0.x, b.0.y)).unwrap());
            all
        };
        let world = sim.world_mut();
        world.insert_resource(Playtest { request: Some(Request::Save), ..default() });
        update(world);
        let before = bodies(world);
        assert!(!before.is_empty(), "premise: the meadow has its sheep");
        world.despawn(before[0].1);
        sim.step_n(default(), 20);
        let world = sim.world_mut();
        assert_eq!(bodies(world).len(), before.len() - 1);
        for _ in 0..2 {
            world.resource_mut::<Playtest>().request = Some(Request::Retry);
            update(world);
            let places = |all: &[(Vec2, Entity)]| all.iter().map(|(at, _)| *at).collect::<Vec<_>>();
            assert_eq!(places(&bodies(world)), places(&before));
        }
        sim.step_n(default(), 20);
        let world = sim.world_mut();
        assert_eq!(bodies(world).len(), before.len(), "one of it, and it goes on");
        world.get_resource_or_insert_with(WorldSourceHotReload::default).applied_count += 1;
        update(world);
        let test = world.resource::<Playtest>();
        assert!(test.saved.is_none() && test.status.starts_with("Points cleared"), "{}", test.status);
    }
}
