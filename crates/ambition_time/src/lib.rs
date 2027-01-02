//! Reusable time vocabulary + Bevy producer for the named-clock dt model
//! (ADR 0010 / 0011).
//!
//! Host games write [`ClockState::time_scale`]. Simulation systems snapshot
//! schedule-local [`Time`] into [`WorldTime`], while presentation systems read
//! the render-frame clock through [`PresentationTime`]. Use typed accessors
//! instead of reading `Time::delta_secs` ad hoc:
//!
//! - [`WorldTime::sim_dt`] for authoritative gameplay state inside the sim
//!   schedule.
//! - [`PresentationTime::scaled_dt`] for render-frame animation that follows
//!   pause / slow motion.
//! - [`PresentationTime::wall_dt`] for UI, audio, hot reload, and debug overlays.
//! - [`WorldTime::player_dt`] for observer cognitive time.
//! - [`WorldTime::entity_dt`] for per-entity proper time inside the sim schedule.

pub mod time_control;

/// The time of day: the world clock that turns through morning, day,
/// evening and night.
pub mod day;
pub mod weather;
pub use day::{ClockAdvanceRequest, DayClock, DayCycle, DayPhase, advance_day_clock};

// Domain-owned rollback declaration; the host supplies the backend registrar.
mod rollback_registration;
pub use rollback_registration::register_rollback_state;

/// This domain's part in the rewind and the session ([`DomainDeclaration`](ambition_snapshot::snapshot::DomainDeclaration)).
pub struct TimeDomain;

impl ambition_snapshot::snapshot::DomainDeclaration for TimeDomain {
    fn rollback_rows<R: ambition_snapshot::snapshot::RollbackRegistrar>(registrar: &mut R) {
        register_rollback_state(registrar);
    }
    /// A session starts at the same clock on every peer, whatever the App
    /// ran before it: the tick (`Q128`), the clock's pace and step (a session
    /// that ended in a hitstop left them below neutral: measured 2026-10-04,
    /// the next began at a pace of 0.42 on that host only), and the time of
    /// day, which is session-relative as the tick is.
    fn session<S: ambition_snapshot::snapshot::SessionRegistrar>(session: &mut S) {
        session
            .reset_with_each_session::<time_control::RequestedClockScale>()
            .reset_with_each_session::<ClockState>()
            .reset_with_each_session::<WorldTime>()
            .reset_with_each_session::<SimTick>()
            .reset_with_each_session::<DayClock>()
            .reset_with_each_session::<weather::WeatherChanges>();
    }
}
mod snapshot_impls;

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// A clock observer — the seam for per-player (or per-agent) cognitive
/// clocks (ADR 0011). A game maps its own player-slot type onto this
/// generic index; in single-player every observer collapses to
/// [`ClockObserver::PRIMARY`].
///
/// Kept a plain `u8` newtype (not coupled to any game's player type) so
/// this crate stays content-free. Convert from a host slot type with a
/// `From`/`Into` impl on the host side.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct ClockObserver(pub u8);

impl ClockObserver {
    /// The local primary observer (player 1 / the single-player observer).
    pub const PRIMARY: ClockObserver = ClockObserver(0);

    /// The raw observer index.
    pub fn index(self) -> u8 {
        self.0
    }
}

/// ADR 0010 vocabulary — sim time, per-observer cognitive time, and
/// unscaled host wall time.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum ClockDomain {
    SimClock,
    PlayerClock(ClockObserver),
    WallClock,
}

/// The current sim-clock scale — the single mutable `f32` the time
/// system owns. Simulation and presentation clocks both read it.
///
/// `1.0` is real-time; `0.0` is fully paused; values in between are
/// hitstop / bullet-time / dev-slowmo. The host game's time-control
/// policy is this resource's only writer (e.g. a feel-tuned smoother
/// ramping it toward a granted target).
///
/// Multiplayer caveat: this is global shared-world — hitstop,
/// bullet-time, and pause affect the whole party. A future build that
/// wants per-player cognitive rates uses the per-entity
/// [`ProperTimeScale`] / [`ClockDomain::PlayerClock`] seam instead,
/// leaving this resource shared.
#[derive(Resource, Clone, Copy, Debug)]
pub struct ClockState {
    /// `wall_dt * time_scale` is the canonical sim dt. See [`WorldTime`].
    pub time_scale: f32,
}

impl Default for ClockState {
    fn default() -> Self {
        Self { time_scale: 1.0 }
    }
}

/// The canonical timeline (netcode N0.1): the index of the simulation step
/// currently executing in this gameplay session. The first step is `1`; `0`
/// names the moment before the first step.
///
/// This is the clock that identifies a moment of simulation — not a wall-clock
/// instant and not a rendered frame. N0.2 input streams are keyed by it, N0.4
/// hashes sim state per value of it, and rollback rewinds to one.
///
/// It advances even while gameplay is suspended — a paused world still has a timeline; its
/// `sim_dt` is simply zero.
///
/// ⛔ SESSION-RELATIVE (`Q128`, decided 2026-10-03). The session-scope
/// activation sets it back to `0`: its installer declares it with
/// `reset_with_each_session` (`sim_core_resources.rs`). It is canonical rollback state, so its whole value
/// is in the peer checksum. An absolute per-App count made two hosts that
/// reached one route by different shell histories disagree from the first
/// compared frame. A resource that stores a tick to compare with this clock
/// later must be session-scoped too, or a reset makes it wait for a tick from
/// the previous session.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SimTick(pub u64);

impl SimTick {
    #[inline]
    pub fn get(self) -> u64 {
        self.0
    }
}

/// Advance [`SimTick`] at the head of each sim step.
///
/// The value names *the step now running*. The tick before the first step is
/// `0`, so the first step is `1`, and "the next step" is always `tick + 1`.
/// The state is all in the resource: a reset to `0` restarts the count exactly,
/// and a rewind restores it with the snapshot. (A `Local` that skipped the
/// first increment did neither: a reset could not clear it, and a rewind to
/// the first frame did not restore it.)
pub fn advance_sim_tick(mut tick: ResMut<SimTick>) {
    tick.0 = tick.0.wrapping_add(1);
}

/// The ticks the simulation stepped in this render frame: the first and the
/// last. A frame whose first step is at or before a tick a presentation
/// reader already took is a rewind: from that tick on, the frame's messages
/// restate what the new branch repeats, and what they leave out was abandoned.
///
/// Host bookkeeping about the simulation, NOT rollback state: restoring it
/// would erase the very rewind it records. Cleared at the head of each frame
/// ([`clear_stepped_ticks`]); a frame that steps nothing leaves it empty.
#[derive(Resource, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SteppedTicks {
    pub first: Option<u64>,
    pub last: Option<u64>,
}

/// Note the step [`SimTick`] now names, after [`advance_sim_tick`].
pub fn record_stepped_tick(tick: Res<SimTick>, stepped: Option<ResMut<SteppedTicks>>) {
    let Some(mut stepped) = stepped else {
        return;
    };
    let tick = tick.get();
    stepped.first = Some(stepped.first.map_or(tick, |first| first.min(tick)));
    stepped.last = Some(tick);
}

/// Start a render frame's [`SteppedTicks`] empty.
pub fn clear_stepped_ticks(mut stepped: ResMut<SteppedTicks>) {
    *stepped = SteppedTicks::default();
}

/// ADR 0011 — per-entity proper-time scale. `1.0` means
/// [`WorldTime::entity_dt`] returns sim dt unchanged.
///
/// Most entities never carry this component; [`ProperTimeScale::or_default`]
/// returns [`ProperTimeScale::ONE`] for the missing-component case.
#[derive(Component, Copy, Clone, Debug, PartialEq)]
pub struct ProperTimeScale(pub f32);

impl Default for ProperTimeScale {
    fn default() -> Self {
        Self::ONE
    }
}

impl ProperTimeScale {
    /// The everywhere-default scale. Returned by lookups for entities
    /// that have no [`ProperTimeScale`] component.
    pub const ONE: ProperTimeScale = ProperTimeScale(1.0);

    /// Read the scalar value.
    pub fn value(self) -> f32 {
        self.0
    }

    /// Resolve an `Option<&ProperTimeScale>` lookup, defaulting to
    /// [`Self::ONE`] when missing. Convenience for animator + AI
    /// systems that query `Option<&ProperTimeScale>` so they don't
    /// require every entity to carry the component.
    pub fn or_default(opt: Option<&ProperTimeScale>) -> ProperTimeScale {
        opt.copied().unwrap_or(Self::ONE)
    }

    /// The rate a body's ACTIONS run at: its own clock rate under the
    /// gameplay dilation put on it ([`ClockDilation`]). Travel reads the
    /// dilation alone.
    pub fn dilated(scale: Option<&ProperTimeScale>, dilation: Option<&ClockDilation>) -> ProperTimeScale {
        ProperTimeScale(Self::or_default(scale).0 * ClockDilation::or_default(dilation).0)
    }
}

/// A GAMEPLAY dilation of one body's whole clock: what a technique's
/// time-scale status asks for (`TimeScalePort`). It slows the body's actions
/// AND its travel.
///
/// ⛔ NOT [`ProperTimeScale`]. That is the rate the body's own clocks run at,
/// which `ambition_relativity2d` measures from a relativistic body's
/// velocity; such a body's coordinate travel stays on world time (ADR 0011
/// keeps body movement on its existing authority). Action readers apply both
/// ([`ProperTimeScale::dilated`]); travel applies only this.
#[derive(Component, Copy, Clone, Debug, PartialEq)]
pub struct ClockDilation(pub f32);

impl Default for ClockDilation {
    fn default() -> Self {
        Self::ONE
    }
}

impl ClockDilation {
    /// No dilation.
    pub const ONE: ClockDilation = ClockDilation(1.0);

    /// An optional lookup, [`Self::ONE`] when the body carries none.
    pub fn or_default(opt: Option<&ClockDilation>) -> ClockDilation {
        opt.copied().unwrap_or(Self::ONE)
    }
}

/// Render-frame access to the wall clock and the current world-clock scale.
///
/// Presentation systems run in [`Update`] even when the authoritative
/// simulation runs in `FixedUpdate` or a rollback schedule. Reading
/// [`WorldTime`] there is incorrect: it contains the most recent simulation
/// step duration (normally 1/60 s), which would be consumed once per rendered
/// frame and make animation speed depend on display refresh rate. This
/// SystemParam reads Bevy's current render-frame [`Time`] directly and applies
/// the same [`ClockState`] scale as the simulation.
///
/// Use this only from presentation / feel-clock systems. Authoritative gameplay
/// continues to use [`WorldTime`].
#[derive(SystemParam)]
pub struct PresentationTime<'w> {
    time: Res<'w, Time>,
    clock: Res<'w, ClockState>,
}

impl PresentationTime<'_> {
    /// Unscaled render-frame delta.
    #[inline]
    pub fn wall_dt(&self) -> f32 {
        self.time.delta_secs()
    }

    /// Render-frame delta under the current global world-clock scale.
    /// Pause, hitstop, and slow motion therefore affect animation without
    /// coupling its cadence to the simulation host's tick duration.
    #[inline]
    pub fn scaled_dt(&self) -> f32 {
        self.wall_dt() * self.clock.time_scale
    }

    /// Render-frame proper-time delta for one entity.
    #[inline]
    pub fn entity_dt(&self, scale: ProperTimeScale) -> f32 {
        self.scaled_dt() * scale.value()
    }
}

/// Per-simulation-step dt snapshot. Prefer [`WorldTime::sim_dt`] for authoritative gameplay.
///
/// The two durations are read through [`WorldTime::wall_dt`] and
/// [`WorldTime::sim_dt`], and written through [`WorldTime::new`],
/// [`WorldTime::set_wall_dt`] and [`WorldTime::set_sim_dt`]. The fields are
/// private, so there is one name for each duration.
#[derive(Resource, Default, Debug, Clone, Copy)]
pub struct WorldTime {
    /// Unscaled duration of the current simulation step. Presentation uses
    /// [`PresentationTime::wall_dt`].
    wall_dt: f32,
    /// `wall_dt * ClockState::time_scale`. The canonical dt for gameplay
    /// timers and simulation-owned animation state. Zero while paused
    /// (`time_scale == 0`).
    sim_dt: f32,
}

impl WorldTime {
    /// A step of `wall_dt` seconds of wall time and `sim_dt` seconds of
    /// simulation time.
    #[inline]
    pub const fn new(wall_dt: f32, sim_dt: f32) -> Self {
        Self { wall_dt, sim_dt }
    }

    /// Set the simulation duration of this step.
    #[inline]
    pub fn set_sim_dt(&mut self, sim_dt: f32) {
        self.sim_dt = sim_dt;
    }

    /// Set the wall duration of this step.
    #[inline]
    pub fn set_wall_dt(&mut self, wall_dt: f32) {
        self.wall_dt = wall_dt;
    }

    /// Dt for the gameplay sim clock — bullet-time / hitstop / pause
    /// scale this. Canonical choice for world-anchored timers,
    /// animation, AI ticks, and any gameplay state machine.
    #[inline]
    pub fn sim_dt(&self) -> f32 {
        self.sim_dt
    }

    /// Unscaled duration of this simulation step. This legacy accessor remains
    /// useful for sim-side control windows that ignore slow motion. Update-stage
    /// UI, audio, and debug systems use [`PresentationTime::wall_dt`] instead.
    #[inline]
    pub fn wall_dt(&self) -> f32 {
        self.wall_dt
    }

    /// The scale this step was taken at: `sim_dt / wall_dt`, read from the same
    /// snapshot as both, so a recorder that writes all three cannot disagree with
    /// itself. `0.0` for a zero-length step, which advanced nothing at any scale.
    #[inline]
    pub fn time_scale(&self) -> f32 {
        if self.wall_dt > 0.0 {
            self.sim_dt / self.wall_dt
        } else {
            0.0
        }
    }

    /// Dt for observer `slot`'s cognitive clock. In single-player this
    /// currently equals [`Self::sim_dt`].
    #[inline]
    pub fn player_dt(&self, _slot: ClockObserver) -> f32 {
        // SP regime: every PlayerClock == SimClock.
        self.sim_dt()
    }

    /// Dt for an arbitrary [`ClockDomain`]. Prefer the typed
    /// accessors above for known domains; this exists for systems
    /// that take a domain as data (the regime-policy dispatch).
    #[inline]
    pub fn dt_for(&self, domain: ClockDomain) -> f32 {
        match domain {
            ClockDomain::SimClock => self.sim_dt(),
            ClockDomain::PlayerClock(slot) => self.player_dt(slot),
            ClockDomain::WallClock => self.wall_dt(),
        }
    }

    /// Per-entity proper-time dt: [`Self::sim_dt`] multiplied by
    /// [`ProperTimeScale`] (`1.0` by default).
    #[inline]
    pub fn entity_dt(&self, scale: ProperTimeScale) -> f32 {
        self.sim_dt() * scale.value()
    }
}

/// THE LENGTH OF ONE SIMULATION STEP, declared by a host that steps the
/// simulation at a fixed rate. Each step then lasts exactly this, in place of
/// its clock's delta.
///
/// ⛔ A FIXED-RATE CLOCK IS NOT A CONSTANT DELTA. The rollback host's clock is
/// `frame × 10⁹ / rate` whole nanoseconds, so at 60 Hz successive deltas are
/// 16 666 666 and 16 666 667 ns by the frame count mod 3. Two matches that
/// start on different frame counts then integrate different dt sequences, and
/// the float difference grows until the outcome differs (MEASURED 2026-10-30:
/// fresh processes of one seeded Smash match fell into two outcome classes).
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct SimStepPeriod(pub f32);

/// Refresh [`WorldTime`] from the schedule-local `Time × ClockState::time_scale`. The
/// simulation schedule invokes this once per authoritative step.
pub fn refresh_world_time(
    time: Res<Time>,
    clock: Res<ClockState>,
    step: Option<Res<SimStepPeriod>>,
    mut world_time: ResMut<WorldTime>,
) {
    let raw = match step {
        Some(step) if time.delta_secs() > 0.0 => step.0,
        _ => time.delta_secs(),
    };
    world_time.wall_dt = raw;
    world_time.sim_dt = raw * clock.time_scale;
}

/// Drop-in producer for a frame-stepped host: installs [`ClockState`] and [`WorldTime`], then
/// refreshes the sim snapshot every [`Update`].
///
/// `init_resource` preserves a host-provided [`ClockState`] inserted
/// before adding the plugin.
///
/// ⛔⛔ **AMBITION'S OWN RUNTIME DOES NOT INSTALL THIS, AND MUST NOT.** It does
/// both halves itself: `init_resource` for the two resources in
/// `ambition_platformer2d_runtime::sim_core_resources`, and
/// [`refresh_world_time`] in its `player_schedule`, where the ordering comment
/// explains why it must publish one coherent `scaled_dt` before the frame's
/// readers. Adding this plugin to an app that already has the runtime would give
/// that system a SECOND, UNORDERED copy — the ordering is the whole point of the
/// runtime's placement, and a bare `Update` registration does not reproduce it.
///
/// ⇒ So the audience is an external frame-stepped host that is NOT using the
/// Ambition runtime. That is a legitimate install path for a foundation
/// capability to offer, and it is why this is not dead code — but nothing in
/// this repository installs it, so treat its behaviour as covered by the unit
/// test below rather than by any production road.
#[derive(Default)]
pub struct TimePlugin;

impl Plugin for TimePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ClockState>()
            .init_resource::<WorldTime>()
            .add_systems(Update, refresh_world_time);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sp_player_clock_equals_sim_clock() {
        let wt = WorldTime::new(1.0 / 60.0, 1.0 / 240.0);
        assert_eq!(wt.sim_dt(), 1.0 / 240.0);
        assert_eq!(wt.player_dt(ClockObserver::PRIMARY), wt.sim_dt());
        assert_eq!(wt.player_dt(ClockObserver(7)), wt.sim_dt());
    }

    #[test]
    fn wall_dt_ignores_sim_scale() {
        let wt = WorldTime::new(1.0 / 60.0, 0.0);
        assert_eq!(wt.wall_dt(), 1.0 / 60.0);
        assert_eq!(wt.sim_dt(), 0.0);
    }

    #[test]
    fn dt_for_dispatches_by_domain() {
        let wt = WorldTime::new(1.0 / 60.0, 1.0 / 480.0);
        assert_eq!(wt.dt_for(ClockDomain::SimClock), wt.sim_dt());
        assert_eq!(wt.dt_for(ClockDomain::WallClock), wt.wall_dt());
        assert_eq!(
            wt.dt_for(ClockDomain::PlayerClock(ClockObserver::PRIMARY)),
            wt.player_dt(ClockObserver::PRIMARY),
        );
    }

    #[test]
    fn entity_dt_default_one_equals_sim_dt() {
        let wt = WorldTime::new(0.016, 0.008);
        assert_eq!(wt.entity_dt(ProperTimeScale::ONE), wt.sim_dt());
    }

    #[test]
    fn entity_dt_scales_sim_dt_by_proper_time() {
        let wt = WorldTime::new(0.016, 0.008);
        assert!((wt.entity_dt(ProperTimeScale(2.0)) - 0.016).abs() < 1e-7);
        assert!((wt.entity_dt(ProperTimeScale(0.5)) - 0.004).abs() < 1e-7);
    }

    #[test]
    fn proper_time_scale_default_is_one() {
        assert_eq!(ProperTimeScale::default(), ProperTimeScale::ONE);
        assert_eq!(ProperTimeScale::default().value(), 1.0);
    }

    #[test]
    fn proper_time_scale_or_default_falls_back_to_one() {
        let some = ProperTimeScale(2.5);
        assert_eq!(ProperTimeScale::or_default(Some(&some)).value(), 2.5);
        assert_eq!(ProperTimeScale::or_default(None), ProperTimeScale::ONE);
    }

    #[test]
    fn time_plugin_refreshes_world_time_from_clock_state() {
        let mut app = App::new();
        app.insert_resource(ClockState { time_scale: 0.5 });
        app.add_plugins(TimePlugin);
        app.insert_resource(Time::<()>::default());
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(16));
        app.update();
        let wt = app.world().resource::<WorldTime>();
        assert!(wt.wall_dt() > 0.0);
        assert!((wt.sim_dt() - wt.wall_dt() * 0.5).abs() < 1e-7);
    }

    #[test]
    fn a_declared_step_period_is_every_steps_length() {
        let mut app = App::new();
        app.insert_resource(ClockState { time_scale: 1.0 });
        app.insert_resource(SimStepPeriod(1.0 / 60.0));
        app.add_plugins(TimePlugin);
        app.insert_resource(Time::<()>::default());
        let mut seen = Vec::new();
        for nanos in [16_666_666, 16_666_667, 16_666_667] {
            app.world_mut()
                .resource_mut::<Time>()
                .advance_by(std::time::Duration::from_nanos(nanos));
            app.update();
            seen.push(app.world().resource::<WorldTime>().sim_dt());
        }
        assert_eq!(seen, vec![1.0 / 60.0; 3], "the step rounds with its clock");
    }

    #[derive(Resource, Default)]
    struct ObservedPresentationTime {
        wall_dt: f32,
        scaled_dt: f32,
        entity_dt: f32,
    }

    fn capture_presentation_time(
        time: PresentationTime,
        mut observed: ResMut<ObservedPresentationTime>,
    ) {
        observed.wall_dt = time.wall_dt();
        observed.scaled_dt = time.scaled_dt();
        observed.entity_dt = time.entity_dt(ProperTimeScale(2.0));
    }

    #[test]
    fn presentation_time_uses_render_delta_not_the_last_sim_tick() {
        let mut app = App::new();
        app.insert_resource(ClockState { time_scale: 0.25 });
        app.insert_resource(WorldTime::new(1.0 / 60.0, 1.0 / 60.0));
        app.insert_resource(Time::<()>::default());
        app.init_resource::<ObservedPresentationTime>();
        app.add_systems(Update, capture_presentation_time);
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(std::time::Duration::from_millis(8));

        app.update();

        let observed = app.world().resource::<ObservedPresentationTime>();
        assert!((observed.wall_dt - 0.008).abs() < 1e-7);
        assert!((observed.scaled_dt - 0.002).abs() < 1e-7);
        assert!((observed.entity_dt - 0.004).abs() < 1e-7);
    }
}


mod gameplay_elapsed_snapshot;

/// Accumulating sim-time (seconds), advanced by the gameplay clock so it slows
/// under bullet-time / freezes on pause alongside every other sim timer
/// (ADR 0010/0011 time-domains discipline). This is the monotone "now" the
/// per-actor brain perception reads: the Smash brain's reaction latency
/// (`obs_history` lookback by `reaction_delay_s`) is inert without it. Distinct
/// from `time_control::SimClock` (a time-*scale* request) — this is elapsed time.
///
/// A component of the session root (C03): each session's clock starts at zero
/// with its root, so two peers that reach one route by different shell
/// histories agree on it, and no reset is owed at a session edge.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct GameplayElapsed(pub f32);
