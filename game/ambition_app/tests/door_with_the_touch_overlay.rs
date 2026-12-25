#![cfg(all(feature = "input", feature = "visible", feature = "mobile_touch"))]

//! THE DOOR, WITH THE TOUCH OVERLAY INSTALLED — because the shipped app has one.
//!
//! the sim harness, in the shell host, and under a rollback host. Every one of
//! those compositions is missing something the binary he runs has:
//! `add_presentation_plugins` installs [`TouchControlsPlugin`]
//! unconditionally whenever `mobile_touch` is compiled — and `desktop_dev`,
//! the default persona, compiles it. There is no runtime boolean gating it on a
//! desktop.
//!
//! and touch is a VIRTUAL DEVICE bound into the same participant map, not
//! a separate `ControlFrame` writer. So it shares the one seam a keyboard
//! interact press travels, and an overlay that publishes a neutral frame, holds
//! a stale `Interaction`, or claims a context would take the press without
//! anything logging a refusal.
//!
//! this test exists to be a NEGATIVE if it passes. Ruling the overlay out
//! is worth as much as catching it: it is the last structural difference between
//! the compositions that work and the binary that does not, and after this the
//! remaining suspects are all machine-local (persisted save, settings, devices).

use ambition_platformer2d::game_shell::ShellCommand;
use ambition_platformer2d::input::{InputParticipant, InputAction};
use ambition_app::app::shell_host;
use bevy::prelude::*;
use leafwing_input_manager::prelude::InputMap;

fn active_room(app: &mut App) -> Option<String> {
    ambition_platformer2d::world::rooms::sole_live_room_spec(app.world()).map(|spec| spec.id.clone())
}

#[test]
fn a_door_still_opens_with_the_touch_overlay_installed() {
    let mut app = App::new();
    ambition_platformer2d::runtime::add_headless_foundation(&mut app);
    app.add_plugins(bevy::text::TextPlugin);
    app.insert_resource(shell_host::AmbitionShellHosted);
    crate::common::in_the_sandbox_hub(&mut app);
    ambition_app::app::init_sandbox_resources(&mut app);
    ambition_app::app::add_simulation_plugins(&mut app);
    app.add_plugins(ambition_platformer2d::host::PlatformerHostPlugins);
    app.add_plugins(ambition_platformer2d::touch_input::TouchControlsPlugin);
    shell_host::compose_ambition_shell_host(&mut app);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1.0 / 60.0),
    ));

    for _ in 0..8 {
        app.update();
    }
    app.world_mut().write_message(ShellCommand::GoTo(
        ambition_content::provider::AMBITION_GAMEPLAY_ROUTE.into(),
    ));
    for _ in 0..40 {
        app.update();
    }

    // The interact key THIS build binds, read from the live map rather than
    // hardcoded — the key differs per preset.
    let interact_key = {
        let world = app.world_mut();
        let mut q = world
            .query_filtered::<&InputMap<InputAction>, With<InputParticipant>>();
        let map = q
            .iter(world)
            .next()
            .expect("the host spawns a primary input participant at boot");
        map.get_buttonlike(&ambition_platformer2d::input::verbs::INTERACT)
            .and_then(|bindings| bindings.iter().find(|binding| matches!(
                // The keyboard's binding: the table lists a pad's first.
                ambition_platformer2d::input::physical_control_of(binding.as_ref()),
                ambition_platformer2d::input::PhysicalControl::Key(_),
            )).cloned())
            .expect("Interact has a binding, or no key opens a door at all")
    };

    // Stand in an authored Door zone of the live room.
    let before = {
        let door = {
            let world = app.world_mut();
            let live_definition = ambition_platformer2d::world::rooms::sole_live_room_definition(world).cloned()
                .expect("the session has a live room");
            let mut rooms = world.query::<&ambition_platformer2d::world::rooms::RoomSet>();
            let zone = rooms
                .iter(world)
                .next()
                .expect("a live session room set")
                .spec(&live_definition).loading_zones
                .iter()
                .find(|zone| {
                    zone.activation
                        == ambition_platformer2d::world::rooms::LoadingZoneActivation::Door
                })
                .cloned()
                .expect("the gameplay start room authors a Door zone");
            let mut player = world.query_filtered::<&mut ambition_platformer2d::actor::BodyKinematics, With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>();
            if let Ok(mut kin) = player.single_mut(world) {
                kin.pos = ambition_platformer2d::engine_core::AabbExt::center(zone.aabb);
                kin.vel = ambition_platformer2d::engine_core::Vec2::ZERO;
            }
            zone
        };
        let _ = door;
        active_room(&mut app).expect("a live room")
    };

    // Ambition's door plays its passage (0.7s) before the room changes.
    for _ in 0..90 {
        interact_key.press(app.world_mut());
        app.update();
        if active_room(&mut app).as_deref() != Some(before.as_str()) {
            return;
        }
    }
    panic!(
        "held the interact key inside a Door zone of '{before}' for 90 frames \
         with the touch overlay installed and the room never changed. The same \
         press opens the same door in `door_entry`'s shipped-host case, which \
         builds everything here EXCEPT `TouchControlsPlugin` — so the overlay is \
         taking the press."
    );
}
