//! Test the developer tools with the full game.
#[cfg(all(feature = "render", feature = "input"))]
mod two_live_rooms_tests {
    use bevy::prelude::*;

    use ambition_platformer2d::dev_tools::DeveloperRuntimeState;
    use ambition_platformer2d::dev_tools::dev_tools::DeveloperTools;
    use ambition_platformer2d::game_shell::{ShellCommand, ShellRouteId};
    use ambition_platformer2d::platformer::lifecycle::{InRoomInstance, LiveRoomInstance};
    use ambition_platformer2d::world::rooms::{LiveRoomDefinition, RoomSet};

    use ambition_dev_ui::debug_overlay::probe::{self, DrawnLabels};

    /// Whether the overlay drew the player's label, how many labels the
    /// renderer did not draw, and the developer HUD's text.
    fn shown(app: &mut App) -> (bool, usize, String) {
        app.update();
        let hud = app
            .world_mut()
            .query_filtered::<&Text, With<ambition_platformer2d::render::rendering::HudText>>()
            .single(app.world())
            .expect("one developer HUD")
            .0
            .clone();
        let drawn = app.world().resource::<DrawnLabels>();
        (drawn.0, drawn.1, hud)
    }

    /// OW1: with two live rooms, the developer overlay and the developer HUD
    /// show the room of the primary body. Before, each read the sole live room
    /// and did not run while two rooms were live: the overlay drew no label
    /// and the HUD stood still on the room it showed last. The control is the
    /// same app with one live room.
    #[test]
    fn the_developer_overlay_and_hud_show_the_primary_bodys_room_while_two_rooms_are_live() {
        let mut app = crate::app::build_visible_app(crate::app::VisibleRenderMode::NoWindow, true);
        probe::install(&mut app);
        app.finish();
        app.update();
        app.world_mut().write_message(ShellCommand::ReplaceWith {
            route: ShellRouteId::new("ambition_gameplay"),
            request: None,
        });
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while app
            .world_mut()
            .query_filtered::<Entity, With<ambition_platformer2d::render::rendering::HudText>>()
            .iter(app.world())
            .next()
            .is_none()
        {
            if std::time::Instant::now() >= deadline {
                use ambition_platformer2d::{
                    load::LoadCoordinator, load_presentation::LoadPresentations,
                };
                let snapshots: Vec<_> = app.world().get_resource::<LoadPresentations>().into_iter()
                    .flat_map(|state| state.iter()).filter_map(|entry| {
                        app.world().get_resource::<LoadCoordinator>().and_then(|coordinator|
                            coordinator.snapshot(&entry.foreground.barrier.load_id, &entry.foreground.barrier.barrier_id))
                    }).collect();
                panic!("the session did not publish its HUD: {snapshots:#?}");
            }
            app.update();
            std::thread::yield_now();
        }
        app.world_mut()
            .resource_mut::<DeveloperRuntimeState>()
            .debug = true;
        {
            let mut tools = app.world_mut().resource_mut::<DeveloperTools>();
            tools.gizmos_enabled = true;
            tools.show_player_hitbox = true;
            tools.show_hud = true;
            tools.compact_hud = false;
        }
        app.world_mut()
            .resource_mut::<ambition_platformer2d::persistence::settings::UserSettings>()
            .gameplay
            .debug_hud_visible = true;

        let (player_label, undrawn, hud) = shown(&mut app);
        assert!(
            player_label,
            "control: one live room: the overlay drew no player label"
        );
        assert_eq!(
            undrawn, 0,
            "control: one live room: the renderer drew every label"
        );
        let (definition, geometry) = {
            let world = app.world_mut();
            let mut roots = world.query_filtered::<(
                &LiveRoomDefinition,
                &ambition_platformer2d::engine_core::RoomGeometry,
            ), With<ambition_platformer2d::session::RoomInstanceRoot>>(
            );
            let (definition, geometry) =
                roots.single(world).expect("the session has one live room");
            (definition.clone(), geometry.clone())
        };
        assert!(
            hud.starts_with(&format!("P1 inspector: {}  ", geometry.0.name)),
            "control: the HUD names the one live room: {hud:?}"
        );

        // A second live room, of another definition and a geometry with its
        // own name. The primary body stands in it.
        let other = {
            let rooms = ambition_platformer2d::platformer::lifecycle::session_world_component::<
                RoomSet,
            >(app.world())
            .expect("the session has a room set");
            let id = &rooms
                .rooms()
                .iter()
                .find(|spec| spec.id != definition.id())
                .expect("the shipped game has two rooms")
                .id;
            rooms.definition_by_id(id).unwrap()
        };
        let mut second_geometry = geometry.clone();
        second_geometry.0.name = "the second live room".to_string();
        let second_room = LiveRoomInstance::from_ordinal(1_000);
        let second = ambition_platformer2d::platformer::lifecycle::spawn_live_room(
            app.world_mut(),
            second_room,
            other.clone(),
        );
        app.world_mut().entity_mut(second).insert(second_geometry);
        let primary = app
            .world_mut()
            .query_filtered::<Entity, With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>()
            .single(app.world())
            .expect("one primary player, whose bundle holds the primary body");
        app.world_mut()
            .entity_mut(primary)
            .insert(InRoomInstance(second_room));

        let (player_label, undrawn, hud) = shown(&mut app);
        assert!(
            player_label,
            "two live rooms: the overlay drew no player label"
        );
        assert_eq!(
            undrawn, 0,
            "two live rooms: the renderer did not draw the labels"
        );
        assert!(
            hud.starts_with("P1 inspector: the second live room  ")
                && hud.contains(&format!(" room {}/", other.catalog_index().expect("an authored room") + 1)),
            "two live rooms: the HUD names the primary body's room: {hud:?}"
        );
        app.world_mut()
            .resource_mut::<DeveloperRuntimeState>()
            .debug = false;
        app.update();
        assert!(
            probe::cleared(&mut app),
            "turning F1 off must remove shapes and labels"
        );
    }
}

#[cfg(all(feature = "dev_tools", feature = "render", feature = "rl_sim"))]
mod playtest {
    use bevy::prelude::*;
    use ambition_platformer2d::{engine_core as ae, time::SimTick};
    use ambition_dev_ui::playtest_probe;
    use crate::{AmbitionSim, Platformer2dSimHarness, TimestepMode};

    #[test]
    fn retry_replays_from_the_same_body_and_tick() {
        let mut sim =
            Platformer2dSimHarness::new_with_timestep(TimestepMode::fixed_60hz()).unwrap();
        sim.step_n(default(), 3);
        let world = sim.world_mut();
        playtest_probe::save(world);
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
            playtest_probe::retry(world);
            assert_eq!(world.resource::<SimTick>().0, tick);
            assert_eq!(position(world), before);
        }
    }

    /// The game keeps its own rollback session with one player. A retry starts
    /// that timeline again, and the session goes on and agrees with itself.
    #[test]
    fn retry_works_under_the_rollback_session_of_the_game() {
        use ambition_platformer2d::rollback::{self, local_session::LocalSessionPolicy};
        let mut sim = Platformer2dSimHarness::new_with_options(
            crate::Platformer2dSimHarnessOptions::default().with_timestep(TimestepMode::fixed_60hz()).with_sync_test_rollback_settings(4, 10),
        ).unwrap();
        rollback::stop_session(sim.world_mut());
        sim.world_mut().insert_resource(LocalSessionPolicy { check_distance: 4, max_prediction_window: 10, autostart: true });
        sim.step_n(default(), 40);
        let world = sim.world_mut();
        assert!(rollback::session_is_active(world) && rollback::locally_rebasable_timeline(world), "premise: the game owns the session");
        playtest_probe::save(world);
        let position = |world: &mut World| {
            world.query_filtered::<&ae::BodyKinematics, With<ambition_platformer2d::platformer::markers::PrimaryPlayer>>().single(world).unwrap().pos
        };
        let (tick, before) = (world.resource::<SimTick>().0, position(world));
        for _ in 0..2 {
            sim.step_n(crate::AgentAction { move_x: 1., ..default() }, 30);
            assert_ne!(position(sim.world_mut()), before);
            let world = sim.world_mut();
            playtest_probe::retry(world);
            assert_eq!((world.resource::<SimTick>().0, position(world)), (tick, before));
            sim.step_n(default(), 40);
            assert!(rollback::session_is_active(sim.world_mut()), "the session goes on");
            assert!(sim.world_mut().resource::<SimTick>().0 > tick, "the time goes on");
            playtest_probe::retry(sim.world_mut());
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
        playtest_probe::save(world);
        let before = bodies(world);
        assert!(!before.is_empty(), "premise: the meadow has its sheep");
        world.despawn(before[0].1);
        sim.step_n(default(), 20);
        let world = sim.world_mut();
        assert_eq!(bodies(world).len(), before.len() - 1);
        for _ in 0..2 {
            playtest_probe::retry(world);
            let places = |all: &[(Vec2, Entity)]| all.iter().map(|(at, _)| *at).collect::<Vec<_>>();
            assert_eq!(places(&bodies(world)), places(&before));
        }
        sim.step_n(default(), 20);
        let world = sim.world_mut();
        assert_eq!(bodies(world).len(), before.len(), "one of it, and it goes on");
        world.get_resource_or_insert_with(WorldSourceHotReload::default).applied_count += 1;
        playtest_probe::check_reload(world);
    }
}
