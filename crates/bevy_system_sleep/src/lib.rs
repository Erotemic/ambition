//! The systems of a feature that nothing uses do not start.
//!
//! A system with nothing to do still fetches its parameters, and an ordinary
//! run condition is a system too. On cold caches each costs microseconds. A
//! game with many features and few of them in use pays that hundreds of times
//! a frame.
//!
//! [`sleep_until`] registers a feature and puts one [`Awake`] flag before each
//! system that the registration adds, in the main world and in a sub-app. While
//! the flag is down, the gate reads it and nothing else: not the parameters of
//! the system, and not its other run conditions. The systems can be those of
//! another crate. Their order does not change.
//!
//! [`SystemSleepPlugin`] sets the flags twice a frame, before `PreUpdate` and
//! before `PostUpdate`. Thus what `Update` makes is drawn in the same frame. A
//! feature stays awake for [`LINGER`] more looks after its last use, so its
//! systems see the removals and the renderer drops its copies.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use bevy_app::{App, First, InternedAppLabel, MainScheduleOrder, Plugin, SpawnScene};
use bevy_ecs::change_detection::{CheckChangeTicks, Tick};
use bevy_ecs::prelude::*;
use bevy_ecs::query::{FilteredAccessSet, QueryFilter, ReadOnlyQueryData};
use bevy_ecs::schedule::{
    BoxedCondition, ConditionWithAccess, InternedScheduleLabel, ScheduleLabel, Schedules, SystemKey,
};
use bevy_ecs::system::{ReadOnlySystem, RunSystemError, System, SystemStateFlags};
use bevy_ecs::world::{unsafe_world_cell::UnsafeWorldCell, DeferredWorld};
use bevy_utils::prelude::DebugName;

/// The looks after its last use for which a feature stays awake. There are two
/// a frame, and the render world is one frame behind.
pub const LINGER: u8 = 8;

/// Whether the systems of one feature run. The systems of all worlds that have
/// a clone read one flag.
///
/// The render world can read it while the main world sets it. That is harmless:
/// a feature wakes before anything of it is extracted, and it sleeps
/// [`LINGER`] looks after all of it is gone.
#[derive(Clone, Debug)]
pub struct Awake(Arc<AtomicBool>);

/// A feature is awake until something looks.
impl Default for Awake {
    fn default() -> Self {
        Self(Arc::new(AtomicBool::new(true)))
    }
}

impl Awake {
    pub fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    pub fn set(&self, awake: bool) {
        self.0.store(awake, Ordering::Relaxed);
    }
}

/// The run condition that this crate puts in place of all the others of a
/// system. It holds them, and asks them only while the feature is awake.
struct Gate {
    awake: Awake,
    others: Vec<BoxedCondition>,
}

impl System for Gate {
    type In = ();
    type Out = bool;

    fn name(&self) -> DebugName {
        DebugName::borrowed("bevy_system_sleep::Gate")
    }

    fn flags(&self) -> SystemStateFlags {
        self.others.iter().fold(SystemStateFlags::empty(), |flags, other| flags | other.flags())
    }

    unsafe fn run_unsafe(&mut self, _: (), world: UnsafeWorldCell) -> Result<bool, RunSystemError> {
        if !self.awake.get() {
            return Ok(false);
        }
        let mut run = true;
        // Each one runs: a condition can keep state.
        for other in &mut self.others {
            // SAFETY: the caller permits the access that `initialize` returned,
            // and that has the access of each of these.
            run &= unsafe { other.run_unsafe((), world) }?;
        }
        Ok(run)
    }

    fn apply_deferred(&mut self, world: &mut World) {
        self.others.iter_mut().for_each(|other| other.apply_deferred(world));
    }

    fn queue_deferred(&mut self, mut world: DeferredWorld) {
        self.others.iter_mut().for_each(|other| other.queue_deferred(world.reborrow()));
    }

    fn initialize(&mut self, world: &mut World) -> FilteredAccessSet {
        let mut access = FilteredAccessSet::new();
        for other in &mut self.others {
            access.extend(other.initialize(world));
        }
        access
    }

    fn check_change_tick(&mut self, check: CheckChangeTicks) {
        self.others.iter_mut().for_each(|other| other.check_change_tick(check));
    }

    fn get_last_run(&self) -> Tick {
        self.others.first().map_or(Tick::new(0), |other| other.get_last_run())
    }

    fn set_last_run(&mut self, last_run: Tick) {
        self.others.iter_mut().for_each(|other| other.set_last_run(last_run));
    }
}

// SAFETY: it reads a flag and runs read-only systems.
unsafe impl ReadOnlySystem for Gate {}

/// Put `awake` before the conditions of one system.
fn gate(conditions: &mut Vec<ConditionWithAccess>, awake: &Awake) {
    let mut access = FilteredAccessSet::new();
    let others = conditions.drain(..).map(|other| {
        access.extend(other.access);
        other.condition
    }).collect();
    let mut gate = ConditionWithAccess::new(Box::new(Gate { awake: awake.clone(), others }));
    gate.access = access;
    conditions.push(gate);
}

/// The systems of each schedule of a world, in the order of the schedule graph.
type Known = Vec<(InternedScheduleLabel, Vec<SystemKey>)>;

fn known(world: &World) -> Known {
    let Some(schedules) = world.get_resource::<Schedules>() else { return Known::new() };
    schedules.iter()
        .map(|(_, schedule)| (schedule.label(), schedule.graph().systems.iter().map(|(key, ..)| key).collect()))
        .collect()
}

/// Gate each system that is not in `before`.
fn gate_the_new(world: &mut World, before: &Known, awake: &Awake) {
    let Some(mut schedules) = world.get_resource_mut::<Schedules>() else { return };
    for (_, schedule) in schedules.iter_mut() {
        let label = schedule.label();
        let old = before.iter().find(|(at, _)| *at == label).map_or(&[][..], |(_, keys)| keys);
        let systems = &mut schedule.graph_mut().systems;
        // The graph keeps its order, so the old ones come up in theirs.
        let mut old = old.iter().peekable();
        let new: Vec<SystemKey> = systems.iter().map(|(key, ..)| key)
            .filter(|key| old.next_if_eq(&key).is_none())
            .collect();
        for key in new {
            if let Some(conditions) = systems.get_conditions_mut(key) {
                gate(conditions, awake);
            }
        }
    }
}

/// The systems of the main world and of each sub-app a registration can add to.
#[derive(Default)]
struct Snapshot(Vec<(Option<InternedAppLabel>, Known)>);

impl Snapshot {
    fn of(app: &App, sub_apps: &[InternedAppLabel]) -> Self {
        let subs = sub_apps.iter()
            .filter_map(|label| Some((Some(*label), known(app.get_sub_app(*label)?.world()))));
        Self(std::iter::once((None, known(app.world()))).chain(subs).collect())
    }

    /// Gate each system that the app has now and did not have then.
    fn gate_the_new(&self, app: &mut App, awake: &Awake) {
        for (label, before) in &self.0 {
            match label {
                None => gate_the_new(app.world_mut(), before, awake),
                Some(label) => {
                    if let Some(sub) = app.get_sub_app_mut(*label) {
                        gate_the_new(sub.world_mut(), before, awake);
                    }
                }
            }
        }
    }
}

/// Bevy finishes plugins in the order that they were added. One of these stands
/// before a registration and one after it, so between them are the systems that
/// its plugins add in [`Plugin::finish`].
struct Finishing {
    before: Arc<Mutex<Snapshot>>,
    sub_apps: Vec<InternedAppLabel>,
    /// The flag, for the one that stands after.
    gate: Option<Awake>,
}

impl Plugin for Finishing {
    fn build(&self, _: &mut App) {}

    fn is_unique(&self) -> bool {
        false
    }

    fn finish(&self, app: &mut App) {
        let mut before = self.before.lock().unwrap();
        match &self.gate {
            None => *before = Snapshot::of(app, &self.sub_apps),
            Some(awake) => before.gate_the_new(app, awake),
        }
    }
}

type InUse = Box<dyn FnMut(&World) -> bool + Send + Sync>;

struct Sleeper {
    /// The type name of `in_use`.
    name: &'static str,
    awake: Awake,
    in_use: InUse,
    linger: u8,
}

/// Each feature that sleeps, and the question that wakes it.
#[derive(Resource, Default)]
pub struct Sleepers(Vec<Sleeper>);

impl Sleepers {
    /// How many features are awake, of how many.
    pub fn count(&self) -> (usize, usize) {
        (self.awake().count(), self.0.len())
    }

    /// The features that are awake, each by the name of the function that asks
    /// whether it is in use.
    pub fn awake(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.0.iter().filter(|sleeper| sleeper.awake.get()).map(|sleeper| sleeper.name)
    }
}

/// Set the flag of each feature ([`Sleepers`]).
pub fn wake_what_is_used(world: &mut World) {
    world.resource_scope(|world, mut sleepers: Mut<Sleepers>| {
        for sleeper in &mut sleepers.0 {
            let used = (sleeper.in_use)(world);
            sleeper.linger = if used { LINGER } else { sleeper.linger.saturating_sub(1) };
            let awake = used || sleeper.linger > 0;
            if sleeper.awake.get() != awake {
                sleeper.awake.set(awake);
            }
        }
    });
}

/// Before `PreUpdate`, and before `PostUpdate`.
#[derive(ScheduleLabel, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WakeSystems {
    AfterFirst,
    AfterUpdate,
}

/// Looks which features are in use. [`sleep_until`] adds it.
pub struct SystemSleepPlugin;

impl Plugin for SystemSleepPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Sleepers>()
            .add_systems(WakeSystems::AfterFirst, wake_what_is_used)
            .add_systems(WakeSystems::AfterUpdate, wake_what_is_used);
        let mut order = app.world_mut().get_resource_or_init::<MainScheduleOrder>();
        order.insert_after(First, WakeSystems::AfterFirst);
        order.insert_after(SpawnScene, WakeSystems::AfterUpdate);
    }
}

/// Asks whether an entity matches `F`.
pub fn any<F: QueryFilter + 'static>() -> impl FnMut(&World) -> bool + Send + Sync + 'static {
    any_match::<(), F>(|()| true)
}

/// Asks whether `is_it` is true of the `D` of an entity.
pub fn any_where<D: ReadOnlyQueryData + 'static>(
    is_it: impl Fn(D::Item<'_, '_>) -> bool + Send + Sync + 'static,
) -> impl FnMut(&World) -> bool + Send + Sync + 'static {
    any_match::<D, ()>(is_it)
}

fn any_match<D: ReadOnlyQueryData + 'static, F: QueryFilter + 'static>(
    is_it: impl Fn(D::Item<'_, '_>) -> bool + Send + Sync + 'static,
) -> impl FnMut(&World) -> bool + Send + Sync + 'static {
    let mut found: Option<QueryState<D, F>> = None;
    move |world| {
        // None until each component that it asks for is registered.
        if found.is_none() {
            found = world.try_query_filtered();
        }
        found.as_mut().is_some_and(|found| found.iter(world).any(&is_it))
    }
}

/// Run `register`. Each system that it adds, in the main world and in
/// `sub_apps`, runs only while `in_use` is true or was a moment ago.
///
/// `in_use` runs twice a frame for each feature, so it must be cheap: is there
/// an asset of this type, is this state on. It must be true before a system of
/// the feature has work to do, and it can be true too often.
///
/// Do not use this for a system that also has work while the feature is not in
/// use, such as one that starts it.
pub fn sleep_until(
    app: &mut App,
    sub_apps: &[InternedAppLabel],
    in_use: impl FnMut(&World) -> bool + Send + Sync + 'static,
    register: impl FnOnce(&mut App),
) {
    if !app.is_plugin_added::<SystemSleepPlugin>() {
        app.add_plugins(SystemSleepPlugin);
    }
    let awake = Awake::default();
    let finishing = Arc::new(Mutex::new(Snapshot::default()));
    let mark = |gate| Finishing { before: finishing.clone(), sub_apps: sub_apps.to_vec(), gate };
    app.add_plugins(mark(None));
    let before = Snapshot::of(app, sub_apps);
    register(app);
    before.gate_the_new(app, &awake);
    app.add_plugins(mark(Some(awake.clone())));
    app.world_mut().resource_mut::<Sleepers>().0.push(Sleeper {
        name: std::any::type_name_of_val(&in_use),
        awake,
        in_use: Box::new(in_use),
        linger: LINGER,
    });
}

#[cfg(test)]
mod tests;
