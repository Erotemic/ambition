//! Send the running game to a room, on request from a tool (the Ambition
//! Editor's dress page, an agent), and photograph it there.
//!
//! A tool writes `.agent/game_requests/goto_room.json` (the directory is
//! `AMBITION_DEV_REQUESTS` when set): `{"id": "...", "room": "...",
//! "screenshot": "path.png", "overview": 4.0}` (`screenshot` and `overview`
//! optional; `overview` photographs through the developer overview camera at
//! that scale of the ordinary view, then puts the camera back). The game answers in
//! `goto_room.status.json` beside it: `requested`, `refused`, `travelling`,
//! `arrived`, `photographed`, or `failed`, with the request's id.
//!
//! ⛔ The jump changes simulation state, so it is a MECHANICAL EDIT: proposed
//! in `MechanicalEditSet::Propose`, admitted or refused by the rollback
//! timeline's owner, and published in `MechanicalEditSet::Publish`, before the
//! simulation advances. What it publishes is `Departure::leave(Destination::
//! Room)` on a carrier entity: the simulation's own departure drive then
//! records the room transition through the lifecycle commit, the road every
//! level's "go on" takes. A refused jump stays pending (a live P2P timeline).
//!
//! `reload.json` (`{"id": "..."}`) asks for a world reload now, as the
//! developer controls' Apply Reload does: the editor writes it after it
//! applies an edit, so the running game shows the edit without a keypress.
//!
//! Host developer state otherwise: the request file, the status file and the
//! screenshot are not rollback-registered and none affects a peer.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use ambition_platformer2d::engine_core::{MechanicalDomain, MechanicalEditAdmission, MechanicalEditSet, PendingMechanicalEdits};
use ambition_platformer2d::platformer::lifecycle::{Departure, Destination};
use ambition_platformer2d::engine_core::ConfirmedFrameBoundary;
use ambition_platformer2d::platformer::lifecycle::{LiveBodyId, LiveRooms, SessionWorldRef};
use ambition_platformer2d::platformer::{markers::PrimaryPlayerOnly, sim_id::SimId};
use ambition_platformer2d::session::lifecycle_commit::{LifecycleIntent, PendingLifecycleCommit, RoomTransitionIntent};
use ambition_platformer2d::world::rooms::RoomSet;
use bevy::prelude::*;

/// How often the request file is looked at.
const POLL: Duration = Duration::from_millis(500);
/// Rendered frames in the room before the photograph, so it has settled.
const SETTLE_FRAMES: u32 = 45;

struct RoomJumpDomain;

fn domain() -> MechanicalDomain {
    MechanicalDomain::of::<RoomJumpDomain>("dev.room_jump")
}

/// The entity whose `Departure` carries a developer's jump.
#[derive(Component)]
struct RoomJumpCarrier;

#[derive(Clone, Debug)]
struct Request {
    /// Empty for a request of the room editor, which reads no status file.
    id: String,
    room: String,
    /// The zone of the room on screen to go through. `None` goes to the room's start.
    through: Option<String>,
    screenshot: Option<PathBuf>,
    /// Photograph through the developer overview camera at this scale of the
    /// ordinary view (a whole room: its size over the view's), then put the
    /// camera back.
    overview: Option<f32>,
}

/// Where the request and status files are: `AMBITION_DEV_REQUESTS`, else
/// `.agent/game_requests` under the working directory.
#[derive(Resource, Clone, Debug)]
pub struct DevRequestDir(pub PathBuf);

/// Host state: the request being served and where it stands.
#[derive(Resource, Default)]
pub(crate) struct RoomJump {
    dir: PathBuf,
    last_seen: Option<SystemTime>,
    /// The reload file's time at the last look; the outer `None` is "not looked yet".
    reload_seen: Option<Option<SystemTime>>,
    since_poll: Duration,
    served: Option<String>,
    waiting: Option<Request>,
    travelling: Option<Request>,
    settle: u32,
    /// When this game started: a request written before it is an old one,
    /// left behind by an earlier run, and is not served.
    started: Option<SystemTime>,
    /// Frames until an overview photograph's camera goes back to the player.
    restore_camera: Option<u32>,
}

pub(crate) fn install(app: &mut App) {
    let dir = std::env::var_os("AMBITION_DEV_REQUESTS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".agent/game_requests"));
    app.insert_resource(DevRequestDir(dir))
        .insert_resource(RoomJump { started: Some(SystemTime::now()), ..default() })
        .add_systems(
            PreUpdate,
            (
                (read_request, propose_room_jump).chain().in_set(MechanicalEditSet::Propose),
                read_reload_request,
                publish_room_jump.in_set(MechanicalEditSet::Publish),
            ),
        )
        .add_systems(Update, follow_room_jump.run_if(ambition_platformer2d::platformer::lifecycle::session_world_exists));
}

impl RoomJump {
    /// Send the player through the exit `zone` of `room`, the room they are in.
    #[cfg(feature = "render")]
    pub(crate) fn go_through(&mut self, room: &str, zone: &str) {
        self.waiting = Some(Request { id: String::new(), room: room.to_owned(), through: Some(zone.to_owned()), screenshot: None, overview: None });
    }
}

fn write_status(jump: &RoomJump, id: &str, room: &str, state: &str, detail: &str) {
    if id.is_empty() { return; }
    let _ = std::fs::create_dir_all(&jump.dir);
    let body = serde_json::json!({"id": id, "room": room, "state": state, "detail": detail});
    let path = jump.dir.join("goto_room.status.json");
    let staged = jump.dir.join(".goto_room.status.json.tmp");
    if std::fs::write(&staged, body.to_string()).is_ok() {
        let _ = std::fs::rename(staged, path);
    }
}

fn read_request(time: Res<Time<Real>>, dir: Res<DevRequestDir>, mut jump: ResMut<RoomJump>) {
    if jump.dir != dir.0 {
        jump.dir = dir.0.clone();
        jump.last_seen = None;
    }
    jump.since_poll += time.delta();
    if jump.since_poll < POLL {
        return;
    }
    jump.since_poll = Duration::ZERO;
    let path = jump.dir.join("goto_room.json");
    let Ok(modified) = std::fs::metadata(&path).and_then(|meta| meta.modified()) else {
        return;
    };
    if jump.last_seen == Some(modified) {
        return;
    }
    let first_look = jump.last_seen.is_none();
    jump.last_seen = Some(modified);
    if first_look && jump.started.is_some_and(|started| modified < started) {
        return;
    }
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        warn!(target: "ambition::room_jump", "{} is not JSON", path.display());
        return;
    };
    let (Some(id), Some(room)) = (value["id"].as_str(), value["room"].as_str()) else {
        warn!(target: "ambition::room_jump", "{} names no id and room", path.display());
        return;
    };
    if jump.served.as_deref() == Some(id) {
        return;
    }
    let request = Request {
        id: id.to_string(),
        room: room.to_string(),
        through: None,
        screenshot: value["screenshot"].as_str().map(PathBuf::from),
        overview: value["overview"].as_f64().map(|scale| scale as f32),
    };
    jump.served = Some(request.id.clone());
    write_status(&jump, &request.id, &request.room, "requested", "");
    jump.waiting = Some(request);
}

fn read_reload_request(
    time: Res<Time<Real>>,
    dir: Res<DevRequestDir>,
    mut jump: ResMut<RoomJump>,
    mut since: Local<Duration>,
    mut actions: MessageWriter<ambition_platformer2d::platformer::developer_hotkeys::DeveloperAction>,
) {
    *since += time.delta();
    if *since < POLL {
        return;
    }
    *since = Duration::ZERO;
    let modified = std::fs::metadata(dir.0.join("reload.json")).and_then(|meta| meta.modified()).ok();
    // A request older than the game is not one; one written since is.
    if jump.reload_seen.replace(modified).is_some_and(|seen| seen != modified) && modified.is_some() {
        actions.write(ambition_platformer2d::platformer::developer_hotkeys::DeveloperAction::ApplyLdtkReload);
    }
}

fn propose_room_jump(jump: Res<RoomJump>, mut pending: ResMut<PendingMechanicalEdits>) {
    if jump.waiting.is_some() {
        pending.propose(domain());
    }
}

/// What a trip through one exit needs: the player, the rooms and the slot of
/// the lifecycle commit.
#[derive(bevy::ecs::system::SystemParam)]
struct Crossing<'w, 's> {
    rooms: Option<SessionWorldRef<'w, 's, RoomSet>>,
    player: Query<'w, 's, (Entity, &'static SimId), PrimaryPlayerOnly>,
    live: LiveRooms<'w, 's>,
    pending: Option<ResMut<'w, PendingLifecycleCommit>>,
    boundary: Option<Res<'w, ConfirmedFrameBoundary>>,
}

impl Crossing<'_, '_> {
    /// Cross as a body that walked into `zone` of `room` does. A lock on the
    /// zone does not hold a developer.
    fn go(&mut self, room: &str, zone: &str) {
        let (Some(rooms), Some(pending), Ok((entity, id))) = (&self.rooms, &mut self.pending, self.player.single()) else { return };
        let Some(way) = rooms.resolve(room).ok().and_then(|from| rooms.transition_through(&from, zone)) else { return };
        let body = LiveBodyId::new(id.clone(), self.live.of(entity));
        let frame = self.boundary.as_deref().map_or(0, |boundary| boundary.current);
        let intent = RoomTransitionIntent::through_zone(body, None, way.target.id(), &way.target_zone);
        let _ = pending.record(frame, LifecycleIntent::Transition(intent));
    }
}

fn publish_room_jump(
    mut commands: Commands,
    mut jump: ResMut<RoomJump>,
    admission: Option<Res<MechanicalEditAdmission>>,
    mut pending: ResMut<PendingMechanicalEdits>,
    mut carriers: Query<&mut Departure, With<RoomJumpCarrier>>,
    mut crossing: Crossing,
) {
    if !pending.is_pending(domain()) {
        return;
    }
    if matches!(admission.as_deref(), Some(MechanicalEditAdmission::Refuse)) {
        if let Some(request) = &jump.waiting {
            write_status(&jump, &request.id, &request.room, "refused", "a rollback timeline this host may not rebase is live; the jump waits");
        }
        return;
    }
    pending.take(domain());
    let Some(request) = jump.waiting.take() else { return };
    if let Some(zone) = &request.through {
        crossing.go(&request.room, zone);
        return;
    }
    match carriers.single_mut() {
        Ok(mut departure) => departure.leave(Destination::Room(request.room.clone())),
        Err(_) => {
            let mut departure = Departure::default();
            departure.leave(Destination::Room(request.room.clone()));
            commands.spawn((Name::new("developer room jump"), RoomJumpCarrier, departure));
        }
    }
    write_status(&jump, &request.id, &request.room, "travelling", "");
    jump.settle = 0;
    jump.travelling = Some(request);
}

/// The room the primary player is in, after the jump; then the photograph.
fn follow_room_jump(
    mut commands: Commands,
    mut jump: ResMut<RoomJump>,
    primary: ambition_platformer2d::world::rooms::PrimaryLiveRoomSpec,
    carriers: Query<&Departure, With<RoomJumpCarrier>>,
    mut tools: Option<ResMut<ambition_platformer2d::dev_tools::dev_tools::DeveloperTools>>,
) {
    if let Some(frames) = jump.restore_camera {
        if frames == 0 {
            if let Some(tools) = tools.as_deref_mut() {
                tools.photograph_overview = None;
            }
            jump.restore_camera = None;
        } else {
            jump.restore_camera = Some(frames - 1);
        }
    }
    let Some(request) = jump.travelling.clone() else { return };
    let here = primary.spec().map(|spec| spec.id.clone());
    if here.as_deref() != Some(request.room.as_str()) {
        if carriers.iter().any(|departure| matches!(departure.state, ambition_platformer2d::platformer::lifecycle::DepartureState::Ended(_))) {
            write_status(&jump, &request.id, &request.room, "failed", "the trip ended without arriving (no such room, or it could not be entered)");
            jump.travelling = None;
        }
        return;
    }
    jump.settle += 1;
    if jump.settle == 1 {
        write_status(&jump, &request.id, &request.room, "arrived", "");
        // An overview an earlier photograph left on goes off now, before
        // this photograph (its countdown can outlast a short trip). The
        // overview is the photograph's own (`photograph_overview`), never the
        // saved overview settings.
        if let Some(tools) = tools.as_deref_mut() {
            tools.photograph_overview = request.overview.map(|scale| scale.max(1.0));
            jump.restore_camera = request.overview.map(|_| u32::MAX);
        }
    }
    let Some(path) = request.screenshot.clone() else {
        jump.travelling = None;
        return;
    };
    if jump.settle < SETTLE_FRAMES {
        return;
    }
    jump.travelling = None;
    photograph(&mut commands, &jump, &request, path);
    if jump.restore_camera.is_some() {
        // A few frames on: the screenshot is read from a frame already drawn.
        jump.restore_camera = Some(10);
    }
}

#[cfg(all(feature = "visible", not(target_arch = "wasm32")))]
fn photograph(commands: &mut Commands, jump: &RoomJump, request: &Request, path: PathBuf) {
    use bevy::render::view::window::screenshot::{save_to_disk, Screenshot};

    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path.clone()));
    write_status(jump, &request.id, &request.room, "photographed", &path.display().to_string());
}

#[cfg(not(all(feature = "visible", not(target_arch = "wasm32"))))]
fn photograph(_commands: &mut Commands, jump: &RoomJump, request: &Request, _path: PathBuf) {
    write_status(jump, &request.id, &request.room, "arrived", "this build draws no window to photograph");
}
