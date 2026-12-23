//! Shared fixtures of the hosted-world tests (NET-AUTHORITY-EXPERIMENT,
//! `docs/planning/engine/hosted-world-networking-experiment.md`): the scene,
//! the inputs of its two players, and the guest's sleeping simulation.

use ambition_platformer2d::sim::{ControlButton, ControlButtons};
use std::collections::BTreeMap;

use ambition_app::Platformer2dSimHarness;
use ambition_platformer2d::engine_core::{BodyKinematics, ControlFrame};
use ambition_platformer2d::platformer::lifecycle::{InRoomInstance, LiveRoomInstance};
use ambition_platformer2d::platformer::sim_id::SimId;

use crate::common::{door_to, doors_cross_at_once};

/// Updates a message waits on the link, as in `two_peers`.
pub(crate) const LATENCY: i32 = 3;
/// Bob's input: he turns at his own rhythm and jumps, so a GGRS peer
/// mispredicts him and rolls back.
pub(crate) fn bobs(frame: i32) -> ControlFrame {
    let right = (frame / 13) % 2 == 0;
    ControlFrame {
        axis_x: if right { 1.0 } else { -1.0 },
        buttons: ControlButtons::NONE.press_if(ControlButton::JUMP, frame % 29 == 0).hold_if(ControlButton::JUMP, frame % 29 < 6),
        ..Default::default()
    }
}

/// Alice holds right and presses attack every ten frames from frame 20.
pub(crate) fn alice_fights(frame: i32) -> ControlFrame {
    ControlFrame { axis_x: 1.0, buttons: ControlButtons::NONE.press_if(ControlButton::ATTACK, frame >= 20 && frame % 10 == 0), ..Default::default() }
}

/// Alice presses interact on frame 30: she leaves through the hub door and
/// Bob stays, so the rest of the run has two live rooms.
pub(crate) fn alice_leaves(frame: i32) -> ControlFrame {
    ControlFrame { buttons: ControlButtons::NONE.press_if(ControlButton::INTERACT, frame == 30).hold_if(ControlButton::INTERACT, (30..33).contains(&frame)), ..Default::default() }
}

/// Put Alice on the door to the hub, which crosses at once.
pub(crate) fn alice_on_the_hub_door(sim: &mut Platformer2dSimHarness) {
    use ambition_platformer2d::engine_core::AabbExt as _;
    doors_cross_at_once(sim);
    let center = door_to(sim, "central_hub_complex").aabb.center();
    sim.teleport_player((center.x, center.y));
}


/// The bodies in `room` (all rooms with `None`), by peer-stable id.
pub(crate) fn bodies(sim: &mut Platformer2dSimHarness, room: Option<LiveRoomInstance>) -> BTreeMap<SimId, [f32; 5]> {
    let world = sim.world_mut();
    world
        .query::<(&SimId, &BodyKinematics, Option<&InRoomInstance>)>()
        .iter(world)
        .filter(|(_, _, at)| room.is_none() || at.map(|at| at.0) == room)
        .map(|(id, body, _)| (id.clone(), [body.pos.x, body.pos.y, body.vel.x, body.vel.y, body.facing]))
        .collect()
}


/// Put every simulation phase of `guest` to sleep: the production guest's
/// gate (`ambition_hosted_world::put_the_simulation_to_sleep`) and room
/// changes too.
pub(crate) fn simulate_nothing(guest: &mut Platformer2dSimHarness) {
    use ambition_platformer2d::sim::{Platformer2dSimulationPhase as Phase, SimScheduleExt as _};
    use bevy::prelude::IntoScheduleConfigs as _;
    let app = guest.app_mut();
    ambition_hosted_world::put_the_simulation_to_sleep(app);
    let schedule = app.sim_schedule();
    app.configure_sets(schedule, Phase::RoomTransition.in_set(ambition_hosted_world::GuestAsleep));
}

/// [`simulate_nothing`], but with the room transition phase awake: the
/// production guest's gate.
pub(crate) fn simulate_nothing_but_room_changes(guest: &mut Platformer2dSimHarness) {
    ambition_hosted_world::put_the_simulation_to_sleep(guest.app_mut());
}

/// The live rooms of `sim` by number, with the definition each builds.
pub(crate) fn live_room_ids(sim: &mut Platformer2dSimHarness) -> Vec<(LiveRoomInstance, String)> {
    use bevy::ecs::system::RunSystemOnce as _;
    sim.world_mut()
        .run_system_once(|rooms: ambition_platformer2d::world::rooms::LiveRoomSpecs| {
            rooms.live_specs().into_iter().map(|(room, spec)| (room, spec.id.clone())).collect::<Vec<_>>()
        })
        .expect("the live rooms are read")
}
