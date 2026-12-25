//! Whether an App is ready: the one fact that tests, the headless acceptance
//! drive and benchmarks wait on.
//!
//! Ready means the selected experience is up and nothing it needs is still
//! arriving: its route is active with no route pending, no load it waits on is preparing,
//! a gameplay reveal gate (if the host installed one) is open, and the music
//! the audio context asks for has begun. It covers only what the selected
//! experience declares; a route's load barrier already names the assets it
//! needs before the route activates.
//!
//! The work behind it runs on other threads (asset decodes, loads), so a wait
//! for it is bounded by time, never by a frame count: under a loaded test
//! process a frame budget that suffices alone runs out first.

use bevy::prelude::*;

/// How long [`step_until_ready`] steps before it gives up.
pub const READINESS_CEILING: std::time::Duration = std::time::Duration::from_secs(120);

/// Each part of readiness, so a wait that ends at the ceiling can say which
/// part was missing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Readiness {
    /// The active shell route, or `None` for an App without a shell router
    /// (a direct or simulation-only host) or one between routes.
    pub route: Option<String>,
    /// A route is pending activation.
    pub route_pending: bool,
    /// No load anything waits on is still preparing.
    pub loads_idle: bool,
    /// The gameplay reveal gate is open, or the host installed none.
    pub reveal_open: bool,
    /// The music the audio context asks for has begun, or it asks for none,
    /// or the App has no music director.
    pub music_begun: bool,
    /// Why each load that failed did so. A route that needs one stays pending.
    pub failed: Vec<String>,
}

impl Readiness {
    pub fn of(world: &World) -> Self {
        let router = world.get_resource::<ambition_platformer2d::game_shell::ShellRouter>();
        // A build without audio (the web default) has no music director.
        #[cfg(feature = "audio")]
        let music_begun = match (
            world.get_resource::<ambition_platformer2d::audio::music::MusicDirectorState>(),
            world.get_resource::<ambition_platformer2d::audio::music::MusicIntent>(),
        ) {
            (Some(director), Some(intent)) => director.has_begun(intent),
            _ => true,
        };
        #[cfg(not(feature = "audio"))]
        let music_begun = true;
        Self {
            route: router
                .and_then(|router| router.active.as_ref())
                .map(|active| active.route_id.as_str().to_owned()),
            route_pending: router.is_some_and(|router| router.pending.is_some()),
            loads_idle: world
                .get_resource::<ambition_platformer2d::load::LoadCoordinator>()
                .is_none_or(|loads| loads.barriers_settled()),
            reveal_open: world
                .get_resource::<ambition_platformer2d::platformer::lifecycle::InitialGameplayReadiness>()
                .is_none_or(|gate| gate.is_ready()),
            music_begun,
            failed: world
                .get_resource::<ambition_platformer2d::load::LoadCoordinator>()
                .map(|loads| loads.failures().map(|failure| failure.developer_detail.clone()).collect())
                .unwrap_or_default(),
        }
    }

    /// Settled, whatever the route: nothing pending, loading or waiting.
    pub fn settled(&self) -> bool {
        !self.route_pending && self.loads_idle && self.reveal_open && self.music_begun
    }

    /// Settled on `route`.
    pub fn ready_on(&self, route: &str) -> bool {
        self.route.as_deref() == Some(route) && self.settled()
    }
}

/// Step `app` until [`Readiness::ready_on`] `route` holds, and answer the
/// frames it took; or, at [`READINESS_CEILING`], the readiness that was
/// missing. A frame that is not ready yields the processor, because what it
/// waits for runs on other threads.
#[cfg(not(target_arch = "wasm32"))]
pub fn step_until_ready(app: &mut App, route: &str) -> Result<usize, Readiness> {
    step_until(app, |readiness, _| readiness.ready_on(route))
}

/// [`step_until_ready`], and `also` holds of the world: for a caller whose
/// endpoint has one more fact of its own (a launcher with no session left).
#[cfg(not(target_arch = "wasm32"))]
pub fn step_until_ready_where(
    app: &mut App,
    route: &str,
    also: impl Fn(&World) -> bool,
) -> Result<usize, Readiness> {
    step_until(app, |readiness, world| readiness.ready_on(route) && also(world))
}

/// [`step_until_ready`] for an App without a shell route to name (a direct or
/// simulation-only host): settled on whatever it runs.
#[cfg(not(target_arch = "wasm32"))]
pub fn step_until_settled(app: &mut App) -> Result<usize, Readiness> {
    step_until(app, |readiness, _| readiness.settled())
}

#[cfg(not(target_arch = "wasm32"))]
fn step_until(app: &mut App, done: impl Fn(&Readiness, &World) -> bool) -> Result<usize, Readiness> {
    let started = std::time::Instant::now();
    let mut frames = 0;
    loop {
        app.update();
        frames += 1;
        let readiness = Readiness::of(app.world());
        if done(&readiness, app.world()) {
            return Ok(frames);
        }
        if started.elapsed() >= READINESS_CEILING {
            return Err(readiness);
        }
        std::thread::yield_now();
    }
}
