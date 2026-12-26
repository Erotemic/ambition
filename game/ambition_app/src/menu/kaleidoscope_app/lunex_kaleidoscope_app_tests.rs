//! Behaviour tests for the cube's interaction seams, driven through the real
//! systems/observers as the app wires them.
use super::*;
use ambition_platformer2d::items::Item;
use crate::menu::dispatch::menu_action_activated;
use crate::menu::model::{build_inventory_pages, system_rows, SYSTEM_VISIBLE_ROWS};
use crate::menu::test_support::{
    click_control, pointer_location, spawn_control, trigger_move, trigger_press, trigger_release,
};
use ambition_platformer2d::characters::brain::ActionSet;
use ambition_platformer2d::platformer::markers::{PlayerEntity, PrimaryPlayer};
use ambition_platformer2d::platformer::schedule::GameMode;

/// The cube's System list wraps vertically (closed list); the Grid clamps (its
/// rows sit below the tab bar, a real UP target). Pins `step_system_row` so a
/// future edit can't silently revert the cube wrap or leak it into the Grid.
#[test]
fn system_row_wrap_is_cube_only() {
    // count = 4 rows (indices 0..=3).
    // Cube (wrap): UP off the top → bottom, DOWN off the bottom → top.
    assert_eq!(step_system_row(0, -1, 4, true), 3, "cube UP off top wraps");
    assert_eq!(
        step_system_row(3, 1, 4, true),
        0,
        "cube DOWN off bottom wraps"
    );
    // Cube interior moves are unchanged.
    assert_eq!(step_system_row(1, 1, 4, true), 2);
    assert_eq!(step_system_row(2, -1, 4, true), 1);
    // Grid (clamp): the ends hold.
    assert_eq!(
        step_system_row(0, -1, 4, false),
        0,
        "grid UP off top clamps"
    );
    assert_eq!(
        step_system_row(3, 1, 4, false),
        3,
        "grid DOWN off bottom clamps"
    );
    // Single-row list: wrap is a no-op, never a divide-by-zero.
    assert_eq!(step_system_row(0, -1, 1, true), 0);
}
use bevy::camera::NormalizedRenderTarget;
use bevy::picking::backend::HitData;
use bevy::picking::events::{Move, Pointer, Press, Release};
use bevy::picking::pointer::{Location, PointerId};

fn base_kaleidoscope_test_app() -> App {
    let mut app = App::new();

    app.add_plugins(bevy::state::app::StatesPlugin);
    app.init_state::<GameMode>();
    app.init_resource::<InventoryUiBackend>();

    app.init_resource::<ambition_platformer2d::input::SeatActiveDevices>();

    app.insert_resource(ambition_platformer2d::items::test_item_catalog().clone());

    app.insert_resource(ambition_content::inventory_layout::InventoryGridLayout(crate::menu::model::flat_grid()));
    app.init_resource::<OwnedItems>();
    app.init_resource::<ambition_platformer2d::dev_tools::dev_tools::DeveloperTools>();
    app.init_resource::<ambition_platformer2d::dev_tools::DeveloperRuntimeState>();
    app.init_resource::<ambition_platformer2d::dev_tools::WorldSourceHotReload>();
    app.init_resource::<ambition_platformer2d::dev_tools::dev_tools::EditableMovementTuning>();
    app.init_resource::<UserSettings>();
    crate::menu::test_support::spawn_inventory_menu(&mut app, Default::default());
    app.add_systems(PostUpdate, crate::menu::lifecycle::aggregate_menu_pause);
    app.init_resource::<ambition_platformer2d::menu::map::MapMenuState>();
    app.init_resource::<MenuControlFrame>();
    app.init_resource::<ambition_platformer2d::input::SeatMenuFrames>();
    app.init_resource::<ambition_platformer2d::platformer::host_intents::HostIntentLedger<
        ambition_platformer2d::items::ItemUseRequested,
    >>();
    app.init_resource::<ambition_platformer2d::platformer::host_intents::HostIntentLedger<
        ambition_platformer2d::items::ItemEquipRequested,
    >>();
    app.init_resource::<ambition_platformer2d::platformer::host_intents::HostIntentLedger<
        ambition_platformer2d::items::ItemStowRequested,
    >>();
    crate::menu::effects::the_simulation_applies_hand_requests(&mut app);
    app.init_resource::<ambition_platformer2d::platformer::host_intents::HostIntentLedger<
        ambition_platformer2d::session::reset::NewGameRequested,
    >>();
    app.init_resource::<ambition_platformer2d::platformer::host_intents::HostIntentLedger<
        ambition_platformer2d::session::leave::ParticipantLeaveRequested,
    >>();
    // nav and the pointer-release observer PUBLISH the chosen action now,
    // and the consumer dispatches it — so a fixture needs BOTH, or a click is
    // announced to nobody. Registered in each harness because every one of
    // them installs one of the publishers.
    app.add_message::<MenuActionActivated<MenuPageAction>>();
    app.add_message::<ambition_platformer2d::game_shell::PauseRequested>();
    app.add_systems(
        Update,
        menu_action_activated
            .after(kaleidoscope_focus_nav)
            // and BEFORE republish, exactly as production chains it: a
            // republish that runs first draws the menu as it was before the
            // action it just announced.
            .before(republish_kaleidoscope_pages),
    );
    app.add_message::<ambition_platformer2d::sfx::OwnedSfxMessage>();
    *app.world_mut().resource_mut::<InventoryUiBackend>() = InventoryUiBackend::LunexKaleidoscope;
    app
}

fn set_kaleidoscope_visible(app: &mut App, visible: bool) {
    crate::menu::test_support::inventory_state_mut(app.world_mut())
        .visible = visible;
}

fn spawn_kaleidoscope_test_player(app: &mut App) -> Entity {
    app.world_mut()
        .spawn((
            PlayerEntity,
            PrimaryPlayer,
        ambition_platformer2d::characters::control::DrivingParticipant(ambition_platformer2d::characters::control::PlayerSlot(0)),
            ActionSet::default(),
            ambition_platformer2d::characters::brain::action_set::IdentityKit::default(),
            ambition_platformer2d::combat::moveset::ActorMoveset::default(),
            ambition_platformer2d::abilities::mana::bank(),
        ))
        .id()
}

// ---- Developer-resource toggles ------------------------------------------

/// Dispatching the resource-backed Developer rows flips the right resource:
/// `DebugOverlay` → `DeveloperRuntimeState::debug`, `SlowMotion` →
/// `DeveloperRuntimeState::slowmo`, `LdtkAutoApply` → `WorldSourceHotReload::auto_apply`
/// — none of which live on `DeveloperTools`. Driven through the real
/// `apply_dev_toggle` path so the cube and pause menu can't drift.
#[test]
fn extra_dev_toggles_flip_their_non_developer_resources() {
    let mut dev = ambition_platformer2d::dev_tools::dev_tools::DeveloperTools::default();
    let mut dev_state = ambition_platformer2d::dev_tools::DeveloperRuntimeState::default();
    let mut ldtk_reload = ambition_platformer2d::dev_tools::WorldSourceHotReload::default();
    let mut backend = InventoryUiBackend::default();

    let debug_before = dev_state.debug;
    let slowmo_before = dev_state.slowmo;
    let auto_before = ldtk_reload.auto_apply;

    for id in [
        DevToggleId::DebugOverlay,
        DevToggleId::SlowMotion,
        DevToggleId::LdtkAutoApply,
    ] {
        apply_dev_toggle(
            DevToggleWrite {
                abilities: None,
                dev: &mut dev,
                dev_state: &mut dev_state,
                ldtk_reload: &mut ldtk_reload,
                backend: &mut backend,
                #[cfg(feature = "portal_render")]
                portal_effect: None,
                #[cfg(feature = "portal_render")]
                portal_camera: None,
                gravity_requests: None,
                clock: None,
            },
            id,
            0,
        );
    }

    assert_eq!(
        dev_state.debug, !debug_before,
        "the debug-overlay row flips DeveloperRuntimeState.debug"
    );
    assert_eq!(
        dev_state.slowmo, !slowmo_before,
        "the slow-motion row flips DeveloperRuntimeState.slowmo"
    );
    assert_eq!(
        ldtk_reload.auto_apply, !auto_before,
        "the LDtk row flips WorldSourceHotReload.auto_apply"
    );
    // The snapshot mirrors the live state for all three (no field drift).
    let snap = dev_snapshot(DevToggleRead {
            abilities: None,
        dev: &dev,
        dev_state: &dev_state,
        ldtk_reload: &ldtk_reload,
        backend: InventoryUiBackend::default(),
        #[cfg(feature = "portal_render")]
        portal_effect: None,
        #[cfg(feature = "portal_render")]
        portal_camera: None,
        base_gravity: None,
        gravity_room: None,
        day_time: None,
    });
    let read = |id: DevToggleId| snap.values.iter().find(|(d, _, _)| *d == id).unwrap().1;
    assert_eq!(read(DevToggleId::DebugOverlay), dev_state.debug);
    assert_eq!(read(DevToggleId::SlowMotion), dev_state.slowmo);
    assert_eq!(read(DevToggleId::LdtkAutoApply), ldtk_reload.auto_apply);
}

/// The Developer "Menu Backend" row exists and dispatching it cycles
/// `InventoryUiBackend` (Grid ↔ Cube) — the in-menu equivalent of the `\`
/// hotkey, wired through the shared `apply_dev_toggle` path so BOTH backends can
/// trigger it. Its snapshot value label reflects the active frontend.
#[test]
fn menu_backend_dev_row_cycles_inventory_backend() {
    // The row is part of the Developer vocabulary and is a cycle (shows a label).
    assert!(DevToggleId::ALL.contains(&DevToggleId::MenuBackend));
    assert!(DevToggleId::MenuBackend.is_cycle());

    let mut dev = ambition_platformer2d::dev_tools::dev_tools::DeveloperTools::default();
    let mut dev_state = ambition_platformer2d::dev_tools::DeveloperRuntimeState::default();
    let mut ldtk_reload = ambition_platformer2d::dev_tools::WorldSourceHotReload::default();
    let mut backend = InventoryUiBackend::Grid;

    // The snapshot label reflects the live backend.
    let label = |b: InventoryUiBackend| {
        dev_snapshot(DevToggleRead {
            abilities: None,
            dev: &dev,
            dev_state: &dev_state,
            ldtk_reload: &ldtk_reload,
            backend: b,
            #[cfg(feature = "portal_render")]
            portal_effect: None,
            #[cfg(feature = "portal_render")]
            portal_camera: None,
            base_gravity: None,
            gravity_room: None,
            day_time: None,
        })
        .values
        .iter()
        .find(|(d, _, _)| *d == DevToggleId::MenuBackend)
        .unwrap()
        .2
        .clone()
    };
    assert_eq!(label(InventoryUiBackend::Grid), "Grid");
    assert_eq!(label(InventoryUiBackend::LunexKaleidoscope), "Cube");

    // Dispatching the row flips the backend Grid → Cube …
    apply_dev_toggle(
        DevToggleWrite {
                abilities: None,
            dev: &mut dev,
            dev_state: &mut dev_state,
            ldtk_reload: &mut ldtk_reload,
            backend: &mut backend,
            #[cfg(feature = "portal_render")]
            portal_effect: None,
            #[cfg(feature = "portal_render")]
            portal_camera: None,
            gravity_requests: None,
            clock: None,
        },
        DevToggleId::MenuBackend,
        0,
    );
    assert_eq!(backend, InventoryUiBackend::LunexKaleidoscope);
    // … and back Cube → Grid.
    apply_dev_toggle(
        DevToggleWrite {
                abilities: None,
            dev: &mut dev,
            dev_state: &mut dev_state,
            ldtk_reload: &mut ldtk_reload,
            backend: &mut backend,
            #[cfg(feature = "portal_render")]
            portal_effect: None,
            #[cfg(feature = "portal_render")]
            portal_camera: None,
            gravity_requests: None,
            clock: None,
        },
        DevToggleId::MenuBackend,
        0,
    );
    assert_eq!(backend, InventoryUiBackend::Grid);
}

/// The day-clock rows show the time and the phase, and each press asks for one
/// step forward, whichever way it is stepped.
#[test]
fn the_day_clock_rows_show_the_time_and_ask_it_to_go_on() {
    use ambition_platformer2d::menu::map::browser::MapTime;
    use ambition_platformer2d::time::{ClockAdvanceRequest, DayPhase};
    struct Asked(Vec<ClockAdvanceRequest>);
    impl ClockAdvanceSink for Asked {
        fn ask(&mut self, request: ClockAdvanceRequest) {
            self.0.push(request);
        }
    }
    let mut dev = ambition_platformer2d::dev_tools::dev_tools::DeveloperTools::default();
    let mut dev_state = ambition_platformer2d::dev_tools::DeveloperRuntimeState::default();
    let mut ldtk_reload = ambition_platformer2d::dev_tools::WorldSourceHotReload::default();
    let mut backend = InventoryUiBackend::default();
    let mut asked = Asked(Vec::new());
    for (id, dir) in [(DevToggleId::AdvanceHour, -1), (DevToggleId::AdvanceDayPhase, 0)] {
        apply_dev_toggle(
            DevToggleWrite {
                abilities: None,
                dev: &mut dev,
                dev_state: &mut dev_state,
                ldtk_reload: &mut ldtk_reload,
                backend: &mut backend,
                #[cfg(feature = "portal_render")]
                portal_effect: None,
                #[cfg(feature = "portal_render")]
                portal_camera: None,
                gravity_requests: None,
                clock: Some(&mut asked),
            },
            id,
            dir,
        );
    }
    assert_eq!(asked.0, vec![ClockAdvanceRequest::Hours(1), ClockAdvanceRequest::NextPhase]);

    let label = |id, day_time| {
        dev_snapshot(DevToggleRead {
            abilities: None,
            dev: &dev,
            dev_state: &dev_state,
            ldtk_reload: &ldtk_reload,
            backend,
            #[cfg(feature = "portal_render")]
            portal_effect: None,
            #[cfg(feature = "portal_render")]
            portal_camera: None,
            base_gravity: None,
            gravity_room: None,
            day_time,
        })
        .values
        .into_iter()
        .find(|(row, _, _)| *row == id)
        .expect("the row is in the snapshot")
        .2
    };
    let evening = Some((MapTime { day: 3, hour: 18, minute: 20 }, DayPhase::Evening));
    assert_eq!(label(DevToggleId::AdvanceHour, evening), "Day 3, 18:20");
    assert_eq!(label(DevToggleId::AdvanceDayPhase, evening), "Evening");
    assert_eq!(label(DevToggleId::AdvanceHour, None), "n/a", "a game with no days");
}

#[test]
fn show_hitboxes_selects_the_geometry_providers() {
    let mut dev = ambition_platformer2d::dev_tools::dev_tools::DeveloperTools::default();
    let mut dev_state = ambition_platformer2d::dev_tools::DeveloperRuntimeState::default();
    let mut ldtk_reload = ambition_platformer2d::dev_tools::WorldSourceHotReload::default();
    dev.set_debug_hitboxes(false);
    assert!(!dev.draws_observer("combat.strikes"));
    assert!(dev.draws_observer("collision.for_subject"));
    let mut backend = InventoryUiBackend::default();

    apply_dev_toggle(
        DevToggleWrite {
                abilities: None,
            dev: &mut dev,
            dev_state: &mut dev_state,
            ldtk_reload: &mut ldtk_reload,
            backend: &mut backend,
            #[cfg(feature = "portal_render")]
            portal_effect: None,
            #[cfg(feature = "portal_render")]
            portal_camera: None,
            gravity_requests: None,
            clock: None,
        },
        DevToggleId::ShowHitboxes,
        0,
    );
    assert!(dev.draws_observer("body.material"));
    assert!(dev.draws_observer("combat.strikes"));
    assert!(dev.draws_observer("collision.for_subject"));

    let snap = dev_snapshot(DevToggleRead {
            abilities: None,
        dev: &dev,
        dev_state: &dev_state,
        ldtk_reload: &ldtk_reload,
        backend: InventoryUiBackend::default(),
        #[cfg(feature = "portal_render")]
        portal_effect: None,
        #[cfg(feature = "portal_render")]
        portal_camera: None,
        base_gravity: None,
        gravity_room: None,
        day_time: None,
    });
    let on = snap
        .values
        .iter()
        .find(|(d, _, _)| *d == DevToggleId::ShowHitboxes)
        .unwrap()
        .1;
    assert!(on, "the toggle shows the selected provider state");
}

// ---- Fix 1: back-edge seeding --------------------------------------------

#[test]
fn back_edge_lands_opposite_the_direction_travelled() {
    // Turning RIGHT brings the viewer-right page to front; to go BACK you turn
    // left, so the cursor lands on the LEFT edge button — and vice-versa.
    let from = MenuPage::Items;
    let right = from.on_viewer_right();
    assert_eq!(back_edge_focus(Some(from), right), MenuFocus::EdgeLeft);
    let left = from.on_viewer_left();
    assert_eq!(back_edge_focus(Some(from), left), MenuFocus::EdgeRight);
    // First open (no prior page) defaults to a highlighted left edge button.
    assert_eq!(back_edge_focus(None, MenuPage::Map), MenuFocus::EdgeLeft);
}

// ---- Fix 4: System-page pointer clicks -----------------------------------

fn click_app() -> (App, Entity) {
    let mut app = base_kaleidoscope_test_app();
    // Feature E: the tap/drag-cancel guard needs the press + move observers in
    // addition to the release-dispatch observer.
    app.add_observer(kaleidoscope_pointer_press);
    app.add_observer(kaleidoscope_pointer_move);
    app.add_observer(kaleidoscope_pointer_release);
    set_kaleidoscope_visible(&mut app, true);
    let player = spawn_kaleidoscope_test_player(&mut app);
    app.update();
    (app, player)
}

fn open_app() -> App {
    let mut app = base_kaleidoscope_test_app();
    app.add_systems(Update, crate::menu::lifecycle::route_menu_lifecycle);
    app.add_observer(kaleidoscope_pointer_move);
    set_kaleidoscope_visible(&mut app, false);
    spawn_kaleidoscope_test_player(&mut app);
    app.update();
    app
}

fn move_control(app: &mut App, action: MenuPageAction) {
    app.world_mut().insert_resource({
        let mut devices = ambition_platformer2d::input::SeatActiveDevices::default();
        devices.mark_primary(ambition_platformer2d::input::ActiveDevice::Mouse);
        devices
    });
    let entity = spawn_control(app, action);
    trigger_move(app, entity, Vec2::new(1.0, 0.0));
    app.update();
}

// ---- Fix 2: shoulder-bumper page turns -----------------------------------

fn nav_app() -> App {
    let mut app = base_kaleidoscope_test_app();
    app.add_systems(Update, kaleidoscope_focus_nav);
    set_kaleidoscope_visible(&mut app, true);
    crate::menu::test_support::active_pages_mut(app.world_mut())
        .active = Some(MenuPage::Items);
    spawn_kaleidoscope_test_player(&mut app);
    app.update();
    app
}

fn system_nav_app(focus: MenuFocus) -> App {
    let mut app = base_kaleidoscope_test_app();
    app.add_systems(Update, kaleidoscope_focus_nav);
    set_kaleidoscope_visible(&mut app, true);
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::System);
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut()).focus =
        focus;
    spawn_kaleidoscope_test_player(&mut app);
    app.update();
    app
}

fn press_bumper(app: &mut App, right: bool) {
    let mut frame = MenuControlFrame::default();
    if right {
        frame.page_right = true;
    } else {
        frame.page_left = true;
    }
    crate::menu::test_support::set_menu_frame(app.world_mut(), frame);
    app.update();
}

fn press_select(app: &mut App) {
    crate::menu::test_support::set_menu_frame(
        app.world_mut(),
        MenuControlFrame {
            select: true,
            ..Default::default()
        },
    );
    app.update();
}

#[test]
fn cube_render_keeps_folding_shut_after_backend_switch() {
    // Actively open on the cube backend → render.
    assert!(cube_render_needed(true, true, true, 1.0, 1.0));
    // Switched to Grid mid-fold (amount still high): MUST still render so the fold completes and
    // the camera deactivates.
    assert!(cube_render_needed(true, false, false, 0.0, 1.0));
    assert!(cube_render_needed(true, false, true, 0.0, 0.5));
    // Fully folded shut on a non-cube backend → stop (no churn, camera already off).
    assert!(!cube_render_needed(true, false, false, 0.0, 0.07));
    // Cube backend selected but menu closed and fully decayed → stop.
    assert!(!cube_render_needed(true, true, false, 0.0, 0.0));
    // Backend feature disabled → never render.
    assert!(!cube_render_needed(false, true, true, 1.0, 1.0));
}

fn press_dir(app: &mut App, left: bool) {
    let mut frame = MenuControlFrame::default();
    if left {
        frame.left = true;
    } else {
        frame.right = true;
    }
    crate::menu::test_support::set_menu_frame(app.world_mut(), frame);
    app.update();
}

fn placeholder_nav_app(page: MenuPage, focus: MenuFocus) -> App {
    let mut app = base_kaleidoscope_test_app();
    app.add_systems(Update, kaleidoscope_focus_nav);
    set_kaleidoscope_visible(&mut app, true);
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(page);
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut()).focus =
        focus;
    spawn_kaleidoscope_test_player(&mut app);
    app.update();
    app
}

fn active_page(app: &App) -> Option<MenuPage> {
    crate::menu::test_support::active_pages(app.world())
        .active
}

/// Without this, selecting the "Menu Backend" row flipped `InventoryUiBackend` mid-frame and the
/// second nav flipped it back — keyboard select on that row appeared to do nothing while a mouse
/// click (a one-shot observer) worked.
#[test]
fn active_backend_nav_consumes_the_select_edge() {
    let mut app = system_nav_app(MenuFocus::System(0));
    crate::menu::test_support::set_menu_frame(
        app.world_mut(),
        MenuControlFrame {
            select: true,
            ..Default::default()
        },
    );
    app.update();
    assert!(
        !app.world()
            .resource::<ambition_platformer2d::input::SeatMenuFrames>()
            .for_seat(0)
            .select,
        "the cube nav (active backend) consumed the select edge"
    );
}

/// The System face routes its `>`/`<` buttons through the SAME `edge_button_nav`
/// as the placeholder faces: an OUTWARD arrow off an edge rotates (landing on the
/// new face's back-edge), an INWARD arrow enters the row list.
#[test]
fn system_edge_outward_arrow_rotates() {
    let mut app = system_nav_app(MenuFocus::EdgeLeft);
    press_dir(&mut app, /* left = */ true); // outward off the < edge
    assert_eq!(
        active_page(&app),
        Some(MenuPage::System.on_viewer_left()),
        "outward arrow off the < edge rotates to the viewer-left page"
    );
}

/// The placeholder faces (Map/Quest) — which have only the two edge buttons — go
/// through the shared `edge_button_nav` too: INWARD crosses to the opposite edge
/// (no rotation), OUTWARD rotates, SELECT rotates.
#[test]
fn placeholder_edge_nav_matches_other_faces() {
    // INWARD (right, from the left edge) crosses to the opposite edge, no rotate.
    let mut inward = placeholder_nav_app(MenuPage::Quest, MenuFocus::EdgeLeft);
    press_dir(&mut inward, /* left = */ false);
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(inward.world()).focus,
        MenuFocus::EdgeRight,
        "inward arrow crosses to the opposite edge"
    );
    assert_eq!(
        active_page(&inward),
        Some(MenuPage::Quest),
        "inward arrow does NOT rotate"
    );

    // OUTWARD (right, from the right edge) rotates to the viewer-right page.
    let mut outward = placeholder_nav_app(MenuPage::Quest, MenuFocus::EdgeRight);
    press_dir(&mut outward, /* left = */ false);
    assert_eq!(
        active_page(&outward),
        Some(MenuPage::Quest.on_viewer_right()),
        "outward arrow rotates"
    );

    // SELECT on an edge rotates.
    let mut selected = placeholder_nav_app(MenuPage::Quest, MenuFocus::EdgeLeft);
    press_select(&mut selected);
    assert_eq!(
        active_page(&selected),
        Some(MenuPage::Quest.on_viewer_left()),
        "select on the < edge rotates to the viewer-left page"
    );
}

/// REGRESSION: on the System face, SELECT while the cursor sits on a `>`/`<` page-turn edge
/// button must ROTATE to that neighbour — exactly like every other face.
#[test]
fn select_on_system_edge_button_turns_the_page() {
    let mut right = system_nav_app(MenuFocus::EdgeRight);
    press_select(&mut right);
    assert_eq!(
        crate::menu::test_support::active_pages(right.world())
            .active,
        Some(MenuPage::System.on_viewer_right()),
        "SELECT on the right edge rotates to the viewer-right page"
    );

    let mut left = system_nav_app(MenuFocus::EdgeLeft);
    press_select(&mut left);
    assert_eq!(
        crate::menu::test_support::active_pages(left.world())
            .active,
        Some(MenuPage::System.on_viewer_left()),
        "SELECT on the left edge rotates to the viewer-left page"
    );
}

#[test]
fn right_bumper_turns_to_the_viewer_right_page() {
    let mut app = nav_app();
    press_bumper(&mut app, true);
    assert_eq!(
        crate::menu::test_support::active_pages(app.world()).active,
        Some(MenuPage::Items.on_viewer_right()),
        "right bumper rotates to the viewer-right page (Fix 2)"
    );
    // The cursor lands on the new page's back-edge button (Fix 1): arriving from
    // the right edge means the LEFT edge button turns back home.
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus,
        MenuFocus::EdgeLeft,
        "cursor seeds onto the back (left) edge button"
    );
}

#[test]
fn left_bumper_turns_to_the_viewer_left_page() {
    let mut app = nav_app();
    press_bumper(&mut app, false);
    assert_eq!(
        crate::menu::test_support::active_pages(app.world()).active,
        Some(MenuPage::Items.on_viewer_left()),
        "left bumper rotates to the viewer-left page (Fix 2)"
    );
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus,
        MenuFocus::EdgeRight,
        "cursor seeds onto the back (right) edge button"
    );
}

#[test]
fn clicking_a_system_entry_drills_in() {
    let (mut app, _player) = click_app();
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::System);
    assert!(
        crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(app.world())
            .open_entry
            .is_none()
    );
    click_control(
        &mut app,
        MenuPageAction::OpenSystemEntry(SystemMenuEntryId::Audio),
    );
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(app.world()).open_entry,
        Some(SystemMenuEntryId::Audio),
        "clicking a System entry drills into it (Fix 4)"
    );
}

#[test]
fn clicking_a_system_setting_applies_it() {
    let (mut app, _player) = click_app();
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::System);
    crate::menu::test_support::menu_component_mut::<KaleidoscopeSystemNav>(app.world_mut())
        .open_entry = Some(SystemMenuEntryId::Video);
    let before = app.world().resource::<UserSettings>().video.show_fps;
    click_control(&mut app, MenuPageAction::System(SettingsOptionId::ShowFps));
    let after = app.world().resource::<UserSettings>().video.show_fps;
    assert_ne!(before, after, "clicking a setting toggles it (Fix 4)");
}

#[test]
fn clicking_back_drills_out_to_the_entry_list() {
    let (mut app, _player) = click_app();
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::System);
    crate::menu::test_support::menu_component_mut::<KaleidoscopeSystemNav>(app.world_mut())
        .open_entry = Some(SystemMenuEntryId::Audio);
    click_control(&mut app, MenuPageAction::CloseSystemEntry);
    assert!(
        crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(app.world())
            .open_entry
            .is_none(),
        "clicking Back drills out to the entry list (Fix 4)"
    );
}

#[test]
fn clicking_a_radio_station_keeps_the_menu_open() {
    // Selecting a radio station auditions it WITHOUT closing the cube, so the
    // user can keep browsing. Audio is absent in this minimal fixture, so the
    // apply no-ops, but the menu must still stay open.
    let (mut app, _player) = click_app();
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::System);
    crate::menu::test_support::menu_component_mut::<KaleidoscopeSystemNav>(app.world_mut())
        .open_entry = Some(SystemMenuEntryId::Radio);
    click_control(
        &mut app,
        MenuPageAction::SystemOption(SystemOptionId::Radio(0)),
    );
    assert!(
        crate::menu::test_support::inventory_state(app.world()).visible,
        "auditioning a station keeps the cube open"
    );
}

#[test]
fn reset_sandbox_action_closes_and_unpauses() {
    // Reset Sandbox closes the cube via a dispatched action (`close_menu = true`). When the
    // menu was opened from gameplay (paused, not opened-from-pause), the action-close must ALSO
    // restore `GameMode::Playing` — exactly like a normal Esc-close — instead of leaving the
    // sim paused with the menu hidden.
    let (mut app, _player) = click_app();
    crate::menu::test_support::active_pages_mut(app.world_mut())
        .active = Some(MenuPage::System);
    // Open the menu from gameplay: paused, but NOT nested under the pause menu.
    app.world_mut()
        .resource_mut::<NextState<GameMode>>()
        .set(GameMode::Paused);
    app.update();
    assert_eq!(
        *app.world().resource::<State<GameMode>>().get(),
        GameMode::Paused,
        "precondition: menu opened from gameplay leaves the sim paused"
    );

    // Dispatch Reset Sandbox through the real pointer release/dispatch path.
    click_control(
        &mut app,
        MenuPageAction::SystemAction(SystemMenuAction::ResetNewGame),
    );

    assert!(
        !crate::menu::test_support::inventory_state(app.world())
            .visible,
        "Reset Sandbox hides the cube"
    );
    app.update();
    assert_eq!(
        *app.world().resource::<State<GameMode>>().get(),
        GameMode::Playing,
        "Reset Sandbox closes the menu AND unpauses (back to Playing)"
    );
}

#[test]
fn reset_all_settings_action_resets_settings_and_closes() {
    // The cube's System menu surfaces Reset All Settings as a top-level Action
    // entry; dispatching it resets every persisted settings/dev resource to
    // defaults (the same set the pause menu's ResetAllSettings restores) and
    // folds the menu shut (close, which also unpauses).
    let (mut app, _player) = click_app();
    crate::menu::test_support::active_pages_mut(app.world_mut())
        .active = Some(MenuPage::System);

    // The IR surfaces Reset All Settings as an always-present Action entry.
    let model = SystemMenuModel::build(
        &UserSettings::default(),
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
    );
    assert!(
        model.entry(SystemMenuEntryId::ResetAllSettings).is_some(),
        "Reset All Settings is surfaced as a top-level entry"
    );

    // Mutate persisted resources away from their defaults.
    app.world_mut()
        .resource_mut::<UserSettings>()
        .audio
        .master_volume = 0.123;
    app.world_mut()
        .resource_mut::<ambition_platformer2d::dev_tools::dev_tools::DeveloperTools>()
        .inspector_visible = true;

    // Dispatch Reset All Settings through the real pointer release/dispatch path.
    click_control(
        &mut app,
        MenuPageAction::SystemAction(SystemMenuAction::ResetAllSettings),
    );

    // UserSettings + DeveloperTools are back to defaults.
    assert_eq!(
        *app.world().resource::<UserSettings>(),
        UserSettings::default(),
        "Reset All Settings restores UserSettings to defaults"
    );
    assert!(
        !app.world()
            .resource::<ambition_platformer2d::dev_tools::dev_tools::DeveloperTools>()
            .inspector_visible,
        "Reset All Settings restores DeveloperTools to defaults"
    );
    // The cube folds shut (same close as Reset Sandbox).
    assert!(
        !crate::menu::test_support::inventory_state(app.world())
            .visible,
        "Reset All Settings closes the cube"
    );
}

#[test]
fn quit_action_writes_app_exit_and_closes() {
    // The cube's System menu surfaces Quit to Desktop as a top-level Action
    // entry; dispatching it writes `AppExit::Success` and folds the menu shut.
    let (mut app, _player) = click_app();
    app.add_message::<bevy::app::AppExit>();
    crate::menu::test_support::active_pages_mut(app.world_mut())
        .active = Some(MenuPage::System);

    // The IR surfaces Quit as an always-present Action entry.
    let model = SystemMenuModel::build(
        &UserSettings::default(),
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
    );
    assert_eq!(
        model.entry(SystemMenuEntryId::Quit).map(|e| &e.target),
        Some(&SystemMenuTarget::Action(SystemMenuAction::Quit)),
        "Quit is surfaced as a top-level Action entry"
    );

    // Dispatch Quit through the real pointer release/dispatch path.
    click_control(
        &mut app,
        MenuPageAction::SystemAction(SystemMenuAction::Quit),
    );

    // An AppExit::Success was written.
    let messages = app.world().resource::<Messages<bevy::app::AppExit>>();
    let mut reader = messages.get_cursor();
    let exits: Vec<_> = reader.read(messages).collect();
    assert_eq!(
        exits,
        vec![&bevy::app::AppExit::Success],
        "Quit dispatches a single AppExit::Success"
    );

    // The cube folds shut (same close as the other immediate actions).
    assert!(
        !crate::menu::test_support::inventory_state(app.world())
            .visible,
        "Quit closes the cube"
    );
}

/// LOCAL-PLAY-MODES Leave: with seat 1 joined on a claimed pad, the primary's
/// System menu offers "Remove Player 2" and no leave of its own. Choosing it
/// writes one stamped leave for seat 1 (the simulation retires the seat on
/// that tick), frees the pad to join again, and closes the menu so the
/// simulation runs.
#[test]
fn remove_player_writes_a_stamped_leave_and_frees_the_pad() {
    use ambition_platformer2d::characters::control::PlayerSlot;
    use ambition_platformer2d::input::seating::{LocalDeviceOrder, PadIdentity};
    use ambition_platformer2d::input::{LocalSeatClaims, ParticipantId};
    use ambition_platformer2d::platformer::host_intents::HostIntentLedger;
    use ambition_platformer2d::session::initial_body::{InitialBodyPolicy, StartingCharacter};
    use ambition_platformer2d::session::leave::ParticipantLeaveRequested;
    use ambition_platformer2d::session::participants::SessionParticipants;
    use bevy::ecs::system::RunSystemOnce as _;

    let (mut app, _player) = click_app();
    let root = app
        .world_mut()
        .query_filtered::<Entity, With<ambition_platformer2d::platformer::lifecycle::SessionRoot>>()
        .single(app.world())
        .expect("the fixture's session root");
    let mut members = SessionParticipants::default();
    members.admit(PlayerSlot(0));
    members.admit(PlayerSlot(1));
    app.world_mut()
        .entity_mut(root)
        .insert((members, InitialBodyPolicy::SpawnCharacter(StartingCharacter::new(""))));
    let pad = app.world_mut().spawn_empty().id();
    let mut order = LocalDeviceOrder::default();
    order.track(&[(pad, PadIdentity::new(None, None, None))]);
    let mut claims = LocalSeatClaims::default();
    claims.claim(ParticipantId(1), order.mark(pad).expect("the pad is connected"));
    app.insert_resource(claims);
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::System);

    let offered = app
        .world_mut()
        .run_system_once(
            |departures: crate::menu::departure::MenuDepartures,
             menus: Query<Entity, With<ambition_platformer2d::inventory_ui::InventoryMenu>>| {
                departures.state(menus.single().expect("one menu"))
            },
        )
        .expect("the departure rows are read");
    assert_eq!(offered, (None, vec![1]), "the primary's menu removes seat 1 and does not leave itself");

    click_control(&mut app, MenuPageAction::SystemAction(SystemMenuAction::LeaveSeat(1)));

    let leaves: Vec<ParticipantLeaveRequested> = app
        .world()
        .resource::<HostIntentLedger<ParticipantLeaveRequested>>()
        .payloads()
        .copied()
        .collect();
    assert_eq!(leaves, vec![ParticipantLeaveRequested { participant: PlayerSlot(1) }]);
    assert!(
        !app.world().resource::<LocalSeatClaims>().is_claimed(ParticipantId(1)),
        "seat 1's pad is free to join again"
    );
    assert!(
        !crate::menu::test_support::inventory_state(app.world()).visible,
        "the menu closes, so the simulation runs the leave"
    );
}

#[test]
fn system_edge_left_moves_inward_to_the_row_list() {
    let mut app = system_nav_app(MenuFocus::EdgeLeft);
    let mut frame = MenuControlFrame::default();
    frame.right = true;
    crate::menu::test_support::set_menu_frame(app.world_mut(), frame);
    app.update();

    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus,
        MenuFocus::System(0),
        "moving right from the < Items button enters the System row list instead of rotating"
    );
    assert_eq!(
        crate::menu::test_support::active_pages(app.world()).active,
        Some(MenuPage::System),
        "the cube stays on the System face while moving into the rows"
    );
}

#[test]
fn system_row_horizontal_moves_to_the_edge_buttons() {
    let mut app = system_nav_app(MenuFocus::System(1));
    let mut frame = MenuControlFrame::default();
    frame.left = true;
    crate::menu::test_support::set_menu_frame(app.world_mut(), frame);
    app.update();

    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus,
        MenuFocus::EdgeLeft,
        "horizontal motion from a row should land on the left edge button"
    );
}

#[test]
fn pointer_motion_selects_a_kaleidoscope_control() {
    let mut app = open_app();
    crate::menu::test_support::inventory_state_mut(app.world_mut()).visible = true;
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::Items);
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut()).focus =
        MenuFocus::EdgeRight;

    move_control(
        &mut app,
        MenuPageAction::ChangePage(MenuPage::Items.on_viewer_left()),
    );

    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus,
        MenuFocus::EdgeLeft,
        "actual pointer motion updates the cube cursor"
    );
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world())
            .last_pointer_focus,
        Some(MenuFocus::EdgeLeft),
        "the hovered focus is remembered for later move dedup"
    );
}

fn test_binding(profile: ambition_platformer2d::input::InputProfile, key: KeyCode, action: ambition_platformer2d::input::InputAction) -> ambition_platformer2d::input::Binding {
    ambition_platformer2d::input::bind(profile, ambition_platformer2d::input::OverrideControl::Key(key), action)
}

use ambition_platformer2d::input::InputProfile;

/// The cube driven by real key input and a resolved recipe.
fn real_input_cube_app(recipe: ambition_platformer2d::input::BindingRecipe) -> App {
    let (map, table) = recipe.resolve();
    use ambition_platformer2d::input::InputAction;
    use ambition_platformer2d::render::rendering::PlayerVisual;
    use leafwing_input_manager::prelude::*;

    let mut app = App::new();

    app.add_plugins(bevy::state::app::StatesPlugin);
    app.add_plugins(bevy::time::TimePlugin);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        std::time::Duration::from_secs_f64(1.0 / 60.0)));
    app.add_plugins(bevy::input::InputPlugin);
    app.add_plugins(InputManagerPlugin::<InputAction>::default());
    app.init_state::<GameMode>();
    app.init_resource::<InventoryUiBackend>();

    app.init_resource::<ambition_platformer2d::input::SeatActiveDevices>();

    app.insert_resource(ambition_platformer2d::items::test_item_catalog().clone());

    app.insert_resource(ambition_content::inventory_layout::InventoryGridLayout(crate::menu::model::flat_grid()));
    app.init_resource::<OwnedItems>();
    app.init_resource::<ambition_platformer2d::dev_tools::dev_tools::DeveloperTools>();
    app.init_resource::<ambition_platformer2d::dev_tools::DeveloperRuntimeState>();
    app.init_resource::<ambition_platformer2d::dev_tools::WorldSourceHotReload>();
    app.init_resource::<ambition_platformer2d::dev_tools::dev_tools::EditableMovementTuning>();
    app.init_resource::<UserSettings>();
    crate::menu::test_support::spawn_inventory_menu(&mut app, Default::default());
    app.add_systems(PostUpdate, crate::menu::lifecycle::aggregate_menu_pause);
    app.init_resource::<ambition_platformer2d::menu::map::MapMenuState>();
    app.init_resource::<MenuControlFrame>();
    app.init_resource::<ambition_platformer2d::input::SeatMenuFrames>();
    app.init_resource::<ambition_platformer2d::platformer::host_intents::HostIntentLedger<
        ambition_platformer2d::items::ItemUseRequested,
    >>();
    app.init_resource::<ambition_platformer2d::platformer::host_intents::HostIntentLedger<
        ambition_platformer2d::items::ItemEquipRequested,
    >>();
    app.init_resource::<ambition_platformer2d::platformer::host_intents::HostIntentLedger<
        ambition_platformer2d::items::ItemStowRequested,
    >>();
    crate::menu::effects::the_simulation_applies_hand_requests(&mut app);
    app.init_resource::<ambition_platformer2d::platformer::host_intents::HostIntentLedger<
        ambition_platformer2d::session::reset::NewGameRequested,
    >>();
    app.init_resource::<ambition_platformer2d::platformer::host_intents::HostIntentLedger<
        ambition_platformer2d::session::leave::ParticipantLeaveRequested,
    >>();
    // nav and the pointer-release observer PUBLISH the chosen action now,
    // and the consumer dispatches it — so a fixture needs BOTH, or a click is
    // announced to nobody. Registered in each harness because every one of
    // them installs one of the publishers.
    app.add_message::<MenuActionActivated<MenuPageAction>>();
    app.add_message::<ambition_platformer2d::game_shell::PauseRequested>();
    app.add_systems(
        Update,
        menu_action_activated
            .after(kaleidoscope_focus_nav)
            // and BEFORE republish, exactly as production chains it: a
            // republish that runs first draws the menu as it was before the
            // action it just announced.
            .before(republish_kaleidoscope_pages),
    );
    app.add_message::<ambition_platformer2d::sfx::OwnedSfxMessage>();
    app.add_systems(
        Update,
        (
            ambition_platformer2d::inventory_ui::declare_inventory_input_context,
            ambition_platformer2d::runtime::input::populate_seat_menu_frames,
            ambition_platformer2d::runtime::input::project_primary_menu_frame,
            crate::menu::lifecycle::route_menu_lifecycle,
            kaleidoscope_focus_nav,
        )
            .chain(),
    );
    *app.world_mut().resource_mut::<InventoryUiBackend>() = InventoryUiBackend::LunexKaleidoscope;

    let mut contexts = ambition_platformer2d::input::ParticipantContexts::default();
    contexts.declare(ambition_platformer2d::input::ContextClaim::capturing(
        ambition_platformer2d::input::GAMEPLAY_CONTEXT,
        ambition_platformer2d::input::participant::context_priority::GAMEPLAY,
    ));
    app.world_mut().spawn((
        ambition_platformer2d::input::InputParticipant::primary(),
        contexts,
        ActionState::<InputAction>::default(),
        map,
        table,
    ));
    app.world_mut().spawn((
        PlayerVisual,
        PlayerEntity,
        PrimaryPlayer,
        ambition_platformer2d::characters::control::DrivingParticipant(
            ambition_platformer2d::characters::control::PlayerSlot(0),
        ),
        ActionSet::default(),
        ambition_platformer2d::characters::brain::action_set::IdentityKit::default(),
        ambition_platformer2d::combat::moveset::ActorMoveset::default(),
        ambition_platformer2d::abilities::mana::bank(),
    ));
    app.update();
    app
}

/// Escape opens from gameplay, then returns from a System page before it closes.
#[test]
fn esc_backs_out_then_closes_the_kaleidoscope_via_real_input() {
    let map = ambition_input_opinions::recipe(ambition_platformer2d::input::PresetId::ArrowsZxc);
    let mut app = real_input_cube_app(map);

    let press_esc = |app: &mut App, down: bool| {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        if down {
            keys.press(KeyCode::Escape);
        } else {
            keys.release(KeyCode::Escape);
        }
    };
    let visible = |app: &App| crate::menu::test_support::inventory_state(app.world()).visible;

    // First Esc press → opens the cube.
    press_esc(&mut app, true);
    app.update();
    press_esc(&mut app, false);
    app.update();
    assert!(visible(&app), "first Esc opens the cube");

    // Back belongs to the open System page, rather than the Start toggle.
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::System);
    crate::menu::test_support::menu_component_mut::<KaleidoscopeSystemNav>(app.world_mut())
        .open_entry = Some(SystemMenuEntryId::Audio);
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut()).focus =
        MenuFocus::System(0);

    // Second Esc press → backs OUT to the entry list (menu stays open).
    press_esc(&mut app, true);
    app.update();
    press_esc(&mut app, false);
    app.update();
    assert!(
        visible(&app),
        "second Esc (nested) backs out one level, keeping the menu open"
    );
    assert!(
        crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(app.world())
            .open_entry
            .is_none(),
        "second Esc drilled out of the open System entry"
    );

    // Third Esc press → now at the top level, CLOSES the cube.
    press_esc(&mut app, true);
    app.update();
    press_esc(&mut app, false);
    app.update();
    assert!(!visible(&app), "third Esc (top level) closes the cube");
}

#[test]
fn page_shortcuts_open_the_requested_page_via_real_input() {
    let map = ambition_input_opinions::recipe(ambition_platformer2d::input::PresetId::ArrowsZxc);
    let mut app = real_input_cube_app(map);
    let tap = |app: &mut App, key| {
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
        app.update();
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(key);
        app.update();
    };
    tap(&mut app, KeyCode::KeyI);
    assert!(!crate::menu::test_support::inventory_state(app.world()).visible);

    app.insert_resource(ambition_platformer2d::input::MenuShortcutPages { inventory: true, map: true });
    tap(&mut app, KeyCode::KeyI);
    assert!(crate::menu::test_support::inventory_state(app.world()).visible);
    assert_eq!(crate::menu::test_support::active_pages(app.world()).active, Some(MenuPage::Items));
    tap(&mut app, KeyCode::KeyM);
    assert_eq!(crate::menu::test_support::active_pages(app.world()).active, Some(MenuPage::Map));
}

#[cfg(feature = "bevy_ui_menu")]
#[test]
fn enter_confirms_and_escape_or_dedicated_pause_interrupts_session_ui() {
    use ambition_platformer2d::input::{ContextClaim, InputParticipant, ParticipantContexts,
        InputAction as Action, DIALOGUE_CONTEXT, CUTSCENE_CONTEXT,
        participant::context_priority};
    for backend in [InventoryUiBackend::Grid, InventoryUiBackend::LunexKaleidoscope] {
        for (context, priority, mode) in [
            (ambition_content::gate_terminal::GATE_TERMINAL_CONTEXT, ambition_content::gate_terminal::GATE_TERMINAL_PRIORITY, GameMode::Playing),
            (DIALOGUE_CONTEXT, context_priority::DIALOGUE, GameMode::Dialogue),
            (CUTSCENE_CONTEXT, context_priority::CUTSCENE, GameMode::Cutscene),
        ] {
            let mut map = ambition_input_opinions::recipe(ambition_platformer2d::input::PresetId::ArrowsZxc);
            // A dedicated Start still opens over any in-session interface.
            map.controls.changes.extend([
                test_binding(InputProfile::Gameplay, KeyCode::F13, Action::Start),
                test_binding(InputProfile::SessionUi, KeyCode::F13, Action::Start),
                test_binding(InputProfile::Paused, KeyCode::F13, Action::Start),
            ]);
            let mut app = real_input_cube_app(map);
            app.insert_resource(backend);
            app.insert_state(mode);
            if backend == InventoryUiBackend::Grid {
                app.add_systems(Update, crate::menu::grid_backend::grid_menu_nav
                    .after(crate::menu::lifecycle::route_menu_lifecycle).before(menu_action_activated));
            }
            {
                let world = app.world_mut();
                let mut query = world.query_filtered::<&mut ParticipantContexts, With<InputParticipant>>();
                query.single_mut(world).unwrap().declare(ContextClaim::capturing(context, priority));
            }
            let tap = |app: &mut App, key| {
                app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
                app.update();
                app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(key);
                app.update();
            };
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Enter);
            app.update();
            assert!(!cube_is_open(&app), "Enter confirms in {context:?}");
            let frame = app.world().resource::<ambition_platformer2d::input::SeatMenuFrames>().for_seat(0);
            assert!(frame.select && !frame.start);
            app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(KeyCode::Enter);
            app.update();
            tap(&mut app, KeyCode::Escape);
            assert!(cube_is_open(&app), "Escape opens pause over {context:?}");
            // Inside the menu Enter selects, so a dedicated Start closes it.
            tap(&mut app, KeyCode::F13);
            assert!(!cube_is_open(&app), "{backend:?}: Start closes the menu over {context:?}");
            assert_eq!(cube_mode(&app), mode);
            tap(&mut app, KeyCode::F13);
            assert!(cube_is_open(&app), "{backend:?}: Start opens over {context:?}");
            assert_eq!(cube_mode(&app), GameMode::Paused);
            assert!(crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(app.world()).open_entry.is_none(), "Start did not confirm the first System row");
            crate::menu::test_support::menu_component_mut::<KaleidoscopeSystemNav>(app.world_mut()).open_entry = Some(SystemMenuEntryId::Audio);
            tap(&mut app, KeyCode::F13);
            assert!(!cube_is_open(&app), "Start closes the whole menu, including a nested page");
            assert_eq!(cube_mode(&app), mode);
        }
    }
}

#[cfg(feature = "bevy_ui_menu")]
#[test]
fn a_shared_start_select_control_opens_pause_then_selects_in_either_backend() {
    use ambition_platformer2d::input::InputAction as Action;
    for backend in [InventoryUiBackend::Grid, InventoryUiBackend::LunexKaleidoscope] {
        for key in [KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::F14] {
            let mut map = ambition_input_opinions::recipe(ambition_platformer2d::input::PresetId::ArrowsZxc);
            if key == KeyCode::F14 {
                map.controls.changes.extend([
                    test_binding(InputProfile::Gameplay, key, Action::Start),
                    test_binding(InputProfile::SessionUi, key, Action::MenuSelect),
                    test_binding(InputProfile::Paused, key, Action::MenuSelect),
                ]);
            }
            let mut app = real_input_cube_app(map);
            app.insert_resource(backend);
            if backend == InventoryUiBackend::Grid {
                app.add_systems(Update, crate::menu::grid_backend::grid_menu_nav
                    .after(crate::menu::lifecycle::route_menu_lifecycle).before(menu_action_activated));
            }
            let tap = |app: &mut App| {
                app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
                app.update();
                app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(key);
                app.update();
            };
            tap(&mut app);
            assert!(cube_is_open(&app), "{backend:?} {key:?}: opens pause");
            assert!(crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(app.world()).open_entry.is_none(), "the opening press does not select");
            crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut()).focus = MenuFocus::System(0);
            tap(&mut app);
            assert!(cube_is_open(&app), "{backend:?} {key:?}: selection keeps pause open");
            assert!(crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(app.world()).open_entry.is_some(), "{backend:?} {key:?}: selects the System entry");
            assert_eq!(cube_mode(&app), GameMode::Paused);
        }
    }
}

/// Back (Backspace / the gamepad East button) closes the cube AND unpauses.
///
/// A Back close that only hid the overlay left the game Paused under no menu:
/// gameplay froze while the menu still opened, and every later open read the
/// stray pause as "opened from pause", so no later close (Reset Sandbox
/// included) restored Playing either.
#[test]
fn back_closes_the_kaleidoscope_and_resumes_play_via_real_input() {
    let map = ambition_input_opinions::recipe(ambition_platformer2d::input::PresetId::ArrowsZxc);
    let mut app = real_input_cube_app(map);
    let tap = |app: &mut App, key: KeyCode| {
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
        app.update();
        app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(key);
        app.update();
    };
    let mode = |app: &App| *app.world().resource::<State<GameMode>>().get();
    let visible = |app: &App| crate::menu::test_support::inventory_state(app.world()).visible;
    assert_eq!(
        mode(&app),
        GameMode::Playing,
        "premise: the game is being played"
    );

    for (round, page) in [MenuPage::System, MenuPage::Items, MenuPage::Map]
        .into_iter()
        .enumerate()
    {
        tap(&mut app, KeyCode::Escape);
        assert!(visible(&app), "round {round}: Esc opens the cube");
        assert_eq!(mode(&app), GameMode::Paused, "round {round}: the open cube pauses");
        crate::menu::test_support::active_pages_mut(app.world_mut())
            .active = Some(page);
        tap(&mut app, KeyCode::Backspace);
        app.update();
        assert!(!visible(&app), "round {round}: Back on the {page:?} face closes the cube");
        assert_eq!(
            mode(&app),
            GameMode::Playing,
            "round {round}: Back on the {page:?} face closed the cube and left the game paused"
        );
    }
}

#[test]
fn a_gameplay_control_shared_with_back_does_not_open_the_menu() {
    use ambition_platformer2d::input::InputAction as Action;
    let mut map = ambition_input_opinions::recipe(ambition_platformer2d::input::PresetId::ArrowsZxc);
    map.controls.changes.extend([
        test_binding(InputProfile::Paused, KeyCode::F13, Action::MenuBack),
        test_binding(InputProfile::Gameplay, KeyCode::F13, ambition_platformer2d::input::verbs::BLINK),
    ]);
    let mut app = real_input_cube_app(map);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::F13);
    app.update();
    assert!(!cube_is_open(&app), "a gameplay binding cannot become a pause fallback");
    let frame = app.world().resource::<ambition_platformer2d::input::SeatMenuFrames>().for_seat(0);
    assert!(!frame.back && !frame.start, "gameplay does not emit UI Back");
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(KeyCode::F13);
    app.update();
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Escape);
    app.update();
    assert!(cube_is_open(&app), "Escape opens from gameplay");
}

#[cfg(feature = "bevy_ui_menu")]
#[test]
fn gamepad_start_pauses_while_east_remains_gameplay_or_contextual_back() {
    for backend in [InventoryUiBackend::Grid, InventoryUiBackend::LunexKaleidoscope] {
    use bevy::input::gamepad::{RawGamepadEvent, RawGamepadButtonChangedEvent};
    let mut app = real_input_cube_app(ambition_input_opinions::recipe(ambition_platformer2d::input::PresetId::ArrowsZxc));
    app.insert_resource(backend);
    if backend == InventoryUiBackend::Grid {
        app.add_systems(Update, crate::menu::grid_backend::grid_menu_nav
            .after(crate::menu::lifecycle::route_menu_lifecycle).before(menu_action_activated));
    }
    let pad = app.world_mut().spawn(Gamepad::default()).id();
    let press = |app: &mut App, button, value| {
        app.world_mut().write_message(RawGamepadEvent::Button(RawGamepadButtonChangedEvent {
            gamepad: pad, button, value,
        }));
        app.update();
    };
    press(&mut app, GamepadButton::East, 1.0);
    assert!(!cube_is_open(&app));
    let frame = app.world().resource::<ambition_platformer2d::input::SeatMenuFrames>().for_seat(0);
    assert!(!frame.back && !frame.start);
    press(&mut app, GamepadButton::East, 0.0);
    press(&mut app, GamepadButton::Start, 1.0);
    press(&mut app, GamepadButton::Start, 0.0);
    assert!(cube_is_open(&app));
    assert_eq!(cube_mode(&app), GameMode::Paused);
    crate::menu::test_support::menu_component_mut::<KaleidoscopeSystemNav>(app.world_mut()).open_entry = Some(SystemMenuEntryId::Audio);
    press(&mut app, GamepadButton::East, 1.0);
    press(&mut app, GamepadButton::East, 0.0);
    assert!(cube_is_open(&app), "{backend:?}: B backs out of the nested page");
    assert!(crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(app.world()).open_entry.is_none());
    press(&mut app, GamepadButton::East, 1.0);
    press(&mut app, GamepadButton::East, 0.0);
    assert!(!cube_is_open(&app));
    assert_eq!(cube_mode(&app), GameMode::Playing);
    }
}

/// ⛔ THE SHARED CURSOR IS NOT THIS BACKEND'S TO MOVE WHILE ITS MENU IS CLOSED.
///
/// `KaleidoscopeCursor` is shared with the flat grid backend — `grid_backend.rs`
/// says so in as many words — and these pointer observers are installed whenever
/// the cube feature is COMPILED, not when the cube is selected. An observer takes
/// no `run_if`, so the press and release observers each carry the backend+open
/// test in their bodies; `kaleidoscope_pointer_move` did not, and a grid menu
/// control carries the same `AmbitionMenuControl<MenuPageAction>` its query
/// matches.
///
/// ⭐ THE CLOSED CASE IS THE ONE A FIXTURE CAN DRIVE, and it is the same gate:
/// `open_app()` leaves the overlay closed, so a move that still reaches the
/// cursor here is the ungated observer.
#[test]
fn a_pointer_move_with_the_cube_closed_does_not_move_the_shared_cursor() {
    let mut app = open_app();
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::Items);
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut()).focus =
        MenuFocus::EdgeRight;

    move_control(
        &mut app,
        MenuPageAction::ChangePage(MenuPage::Items.on_viewer_left()),
    );

    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus,
        MenuFocus::EdgeRight,
        "a pointer move with the overlay CLOSED must not move the cursor both \
         backends read"
    );
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world())
            .last_pointer_focus,
        None,
        "and it must not record a hover either — the open path clears this field \
         precisely because a stale one selects on open"
    );
}

#[test]
fn another_participants_pad_does_not_block_mouse_focus_in_a_cube_menu() {
    let (mut app, _) = click_app();
    let primary = crate::menu::test_support::menu_id(app.world());
    app.world_mut().get_mut::<ActiveMenuPages<MenuPage, MenuPageAction>>(primary).unwrap()
        .active = Some(MenuPage::Items);
    app.world_mut().get_mut::<KaleidoscopeCursor>(primary).unwrap().mark_keyboard(MenuFocus::EdgeRight);
    let control = spawn_control(&mut app, MenuPageAction::ChangePage(MenuPage::Items.on_viewer_left()));
    let mut cursor = KaleidoscopeCursor::default();
    cursor.mark_keyboard(MenuFocus::Item(0));
    let secondary = app.world_mut().spawn((
        crate::menu::MenuInstance,
        ambition_platformer2d::inventory_ui::InventoryMenu {
            owner: ambition_platformer2d::input::ParticipantId::SECONDARY,
        },
        ambition_platformer2d::inventory_ui::InventoryUiState { visible: true, ..default() },
        ActiveMenuPages::<MenuPage, MenuPageAction>::default(),
        cursor,
    )).id();
    app.world_mut().resource_mut::<ambition_platformer2d::input::SeatActiveDevices>()
        .mark(1, ambition_platformer2d::input::ActiveDevice::Gamepad(Default::default()));
    trigger_move(&mut app, control, Vec2::X);
    assert_eq!(app.world().get::<KaleidoscopeCursor>(primary).unwrap().focus(), MenuFocus::EdgeLeft);
    assert_eq!(app.world().get::<KaleidoscopeCursor>(secondary).unwrap().focus(), MenuFocus::Item(0));
}

#[test]
fn opening_the_kaleidoscope_clears_stale_pointer_hover_state() {
    let mut app = open_app();
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut())
        .last_pointer_focus = Some(MenuFocus::Item(7));
    crate::menu::test_support::menu_frame_mut(app.world_mut()).start = true;
    crate::menu::test_support::inventory_state_mut(app.world_mut()).visible = false;
    app.update();

    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world())
            .last_pointer_focus,
        None,
        "opening the cube clears stale pointer hover state so parked hover cannot select immediately"
    );
}

// ---- Republish value gate --------------------------------------------------

#[derive(Resource, Default)]
struct PageRepublishCount(u32);

fn count_page_republishes(
    pages: Single<Ref<ActiveMenuPages<MenuPage, MenuPageAction>>>,
    mut count: ResMut<PageRepublishCount>,
) {
    if pages.is_changed() {
        count.0 = count.0.saturating_add(1);
    }
}

#[test]
fn dirty_resource_ticks_without_value_changes_do_not_republish_cube_pages() {
    let mut app = base_kaleidoscope_test_app();
    app.init_resource::<PageRepublishCount>();
    app.add_systems(
        Update,
        (
            cache_system_menu,
            republish_kaleidoscope_pages,
            count_page_republishes,
        )
            .chain(),
    );
    set_kaleidoscope_visible(&mut app, true);
    crate::menu::test_support::active_pages_mut(app.world_mut())
        .active = Some(MenuPage::Items);

    app.update();
    let initial = app.world().resource::<PageRepublishCount>().0;
    assert_eq!(
        initial, 1,
        "first visible frame publishes the cube pages once"
    );

    // Reproduce the runtime false positive exactly: dirty both resource ticks while
    // preserving every value used by the page renderer.
    app.world_mut().resource_mut::<OwnedItems>().set_changed();
    app.world_mut().resource_mut::<UserSettings>().set_changed();
    app.update();

    assert_eq!(
        app.world().resource::<PageRepublishCount>().0,
        initial,
        "change ticks alone must not republish identical cube pages",
    );
}

/// The value key must still invalidate immediately for genuine inventory and settings
/// edits; removing change-tick gating must not make the cube stale.
#[test]
fn real_inventory_and_settings_value_changes_republish_cube_pages() {
    let mut app = base_kaleidoscope_test_app();
    app.init_resource::<PageRepublishCount>();
    app.add_systems(
        Update,
        (
            cache_system_menu,
            republish_kaleidoscope_pages,
            count_page_republishes,
        )
            .chain(),
    );
    set_kaleidoscope_visible(&mut app, true);
    crate::menu::test_support::active_pages_mut(app.world_mut())
        .active = Some(MenuPage::Items);

    app.update();
    assert_eq!(app.world().resource::<PageRepublishCount>().0, 1);

    app.world_mut()
        .resource_mut::<OwnedItems>()
        .grant(ambition_platformer2d::items::test_item_catalog(), ambition_platformer2d::items::test_item("healthcell"), 1);
    app.update();
    assert_eq!(
        app.world().resource::<PageRepublishCount>().0,
        2,
        "a real inventory value change republishes",
    );

    let current = app.world().resource::<UserSettings>().video.show_fps;
    app.world_mut()
        .resource_mut::<UserSettings>()
        .video
        .show_fps = !current;
    app.update();
    assert_eq!(
        app.world().resource::<PageRepublishCount>().0,
        3,
        "a real settings value change republishes",
    );
}

// ---- Bug 2: click/tap activation survives a hover-driven republish ---------
//
// The fix moves the highlight + detail text in place (no rebuild on a cursor-only move). These
// tests reproduce the drop and assert the click now dispatches.

/// A stand-in for the lib's `rebuild_cube_faces`: despawn every `AmbitionMenuControl`
/// and respawn the actionable controls from `pages.pages`, under the SAME gate the real
/// renderer uses — a change in the published `version` or `active` page, NEVER
/// `pages.is_changed()`. The real renderer deliberately ignores Bevy's broad resource change
/// tick; mirroring that gate here is what lets these tests catch a host republish that forgets
/// the `version` bump (the "menu never updates on drill-down" break).
///
/// ⚠ It deliberately despawns MORE than the renderer does. Past that shared gate the
/// real `rebuild_cube_faces` compares each published page against the
/// `RenderedFace` the live face was built from and rebuilds only the faces whose
/// content moved, so it can leave controls standing that this double destroys.
/// That asymmetry is the safe direction for these tests: a press/release or focus
/// path that survives the wholesale respawn here survives the narrower one there.
/// The per-face narrowing has its own tests in `ambition_menu_kaleidoscope`.
fn fake_rebuild_cube_faces(
    mut commands: Commands,
    pages: Single<(Entity, &ActiveMenuPages<MenuPage, MenuPageAction>)>,
    existing: Query<Entity, With<AmbitionMenuControl<MenuPageAction>>>,
    mut last_version: Local<Option<u64>>,
    mut last_active: Local<Option<MenuPage>>,
) {
    let (menu, pages) = pages.into_inner();
    if *last_version == Some(pages.version) && *last_active == pages.active {
        return;
    }
    *last_version = Some(pages.version);
    *last_active = pages.active;
    for entity in &existing {
        commands.entity(entity).despawn();
    }
    for page in &pages.pages {
        for node in &page.nodes {
            if let ambition_platformer2d::menu::MenuNode::Control {
                kind,
                action: Some(action),
                ..
            } = node
            {
                commands.spawn((
                    ambition_platformer2d::menu::MenuSurface(menu),
                    AmbitionMenuControl::<MenuPageAction> {
                        kind: *kind,
                        action: Some(action.clone()),
                        focus: ambition_platformer2d::menu::MenuFocusKey::default(),
                    },
                    MenuVisualState::default(),
                ));
            }
        }
    }
}

/// Drives the genuine despawn-on-republish path.
fn bug2_app(active: MenuPage) -> App {
    let mut app = base_kaleidoscope_test_app();
    app.add_systems(
        Update,
        (
            cache_system_menu,
            republish_kaleidoscope_pages,
            kaleidoscope_sync_focus_visuals,
            sync_menu_detail_text,
            fake_rebuild_cube_faces,
        )
            .chain(),
    );
    app.add_observer(kaleidoscope_pointer_press);
    app.add_observer(kaleidoscope_pointer_move);
    app.add_observer(kaleidoscope_pointer_release);
    set_kaleidoscope_visible(&mut app, true);
    crate::menu::test_support::active_pages_mut(app.world_mut())
        .active = Some(active);
    spawn_kaleidoscope_test_player(&mut app);
    // First update: republish builds the page data, fake_rebuild spawns controls.
    app.update();
    app
}

/// The live control entity carrying `action` (the one the renderer spawned).
fn control_entity(app: &mut App, action: MenuPageAction) -> Entity {
    let mut q = app
        .world_mut()
        .query::<(Entity, &AmbitionMenuControl<MenuPageAction>)>();
    q.iter(app.world())
        .find(|(_, c)| c.action.as_ref() == Some(&action))
        .map(|(e, _)| e)
        .unwrap_or_else(|| panic!("no live control for {action:?}"))
}

/// The action must still dispatch because it was captured at press time — entity-independent.
///
/// Under the OLD `Pointer<Click>` path this dropped the activation: the press
/// entity was gone by release, so the compound click never resolved.
fn hover_then_click(app: &mut App, move_to: MenuPageAction, click_target: MenuPageAction) {
    // The entity a real pointer press latches onto, captured BEFORE the rebuild.
    let target = control_entity(app, click_target);
    // 1. PRESS the target: arms the menu interaction.
    app.world_mut().trigger(Pointer::new(
        PointerId::Mouse,
        pointer_location(),
        Press {
            button: bevy::picking::pointer::PointerButton::Primary,
            hit: HitData::new(target, 0.0, None, None),
            // bevy 0.19: consecutive-press counter; a single synthetic press is 1.
            count: 1,
        },
        target,
    ));
    // 2. Hover-move onto a different control: changes `cursor.focus`, which the
    //    republish bakes into pages → fake_rebuild despawns `target`.
    let move_target = control_entity(app, move_to);
    app.world_mut().trigger(Pointer::new(
        PointerId::Mouse,
        pointer_location(),
        Move {
            hit: HitData::new(move_target, 0.0, None, None),
            delta: Vec2::new(2.0, 0.0),
        },
        move_target,
    ));
    app.update();
    // 3. RELEASE. The release entity (`target`) may now be despawned, but the
    //    handler dispatches the action STORED at press time, not the release
    //    entity — so the activation survives the rebuild (the fix).
    app.world_mut().trigger(Pointer::new(
        PointerId::Mouse,
        pointer_location(),
        Release {
            button: bevy::picking::pointer::PointerButton::Primary,
            hit: HitData::new(target, 0.0, None, None),
        },
        target,
    ));
    app.update();
}

#[test]
fn bug2_item_equip_click_survives_a_hover_republish() {
    let mut app = bug2_app(MenuPage::Items);
    // Two owned, equippable (held-item) weapons so both an equip target and a
    // distinct hover target exist as live controls.
    {
        let mut owned = app.world_mut().resource_mut::<OwnedItems>();
        owned.grant(ambition_platformer2d::items::test_item_catalog(), ambition_platformer2d::items::test_item("grapple"), 1);
        owned.grant(ambition_platformer2d::items::test_item_catalog(), ambition_platformer2d::items::test_item("gunsword"), 1);
    }
    app.update();
    assert!(
        crate::menu::effects::hand_of_primary_player(app.world_mut()) != Some(ambition_platformer2d::items::test_item("grapple")),
        "precondition: Blink not equipped yet"
    );
    // Hover Axe (moves focus → old rebuild), then click Blink (was despawned).
    hover_then_click(
        &mut app,
        MenuPageAction::Equip(crate::menu::model::flat_cell("gunsword"), ambition_platformer2d::items::test_item("gunsword")),
        MenuPageAction::Equip(crate::menu::model::flat_cell("grapple"), ambition_platformer2d::items::test_item("grapple")),
    );
    assert!(
        crate::menu::effects::hand_of_primary_player(app.world_mut()) == Some(ambition_platformer2d::items::test_item("grapple")),
        "clicking an item after a hover-move must still equip it (Bug 2)"
    );
}

#[test]
fn bug2_page_turn_click_survives_a_hover_republish() {
    let mut app = bug2_app(MenuPage::Items);
    app.update();
    let target_page = MenuPage::Items.on_viewer_right();
    // Hover the LEFT edge (moves focus), then click the RIGHT edge (page turn).
    hover_then_click(
        &mut app,
        MenuPageAction::ChangePage(MenuPage::Items.on_viewer_left()),
        MenuPageAction::ChangePage(target_page),
    );
    assert_eq!(
        crate::menu::test_support::active_pages(app.world())
            .active,
        Some(target_page),
        "clicking a page-turn edge after a hover-move must still turn the page (Bug 2)"
    );
}

#[test]
fn bug2_system_row_click_survives_a_hover_republish() {
    let mut app = bug2_app(MenuPage::System);
    app.update();
    assert!(
        crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(app.world())
            .open_entry
            .is_none(),
        "precondition: no System entry open"
    );
    // Hover the Video entry (moves focus), then click the Audio entry (drill in).
    hover_then_click(
        &mut app,
        MenuPageAction::OpenSystemEntry(SystemMenuEntryId::Video),
        MenuPageAction::OpenSystemEntry(SystemMenuEntryId::Audio),
    );
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(app.world()).open_entry,
        Some(SystemMenuEntryId::Audio),
        "clicking a System row after a hover-move must still drill in (Bug 2)"
    );
}

/// Prove the whole seam end to end: a drill-in click republishes, bumps the version, and the
/// (gate-faithful) renderer swaps the face's controls to the drilled-in screen.
#[test]
fn drilling_into_a_system_entry_republishes_and_rebuilds_the_face() {
    let mut app = bug2_app(MenuPage::System);
    app.update();
    let version_before = crate::menu::test_support::active_pages(app.world())
        .version;

    click_control(
        &mut app,
        MenuPageAction::OpenSystemEntry(SystemMenuEntryId::Audio),
    );

    let pages = crate::menu::test_support::active_pages(app.world());
    assert_ne!(
        pages.version, version_before,
        "a drill-in republish must bump the published version — it is the \
         renderer's ONLY content-invalidation signal"
    );
    // The rendered face now carries the drilled-in Audio screen (its Back row),
    // not the stale entry list. `control_entity` panics if the rebuild never ran.
    control_entity(&mut app, MenuPageAction::CloseSystemEntry);
}

// ---- Features C/D/E: scroll position + tap/drag cancel --------------------

/// A System fixture drilled into Developer (16 toggles + Back = a list LONGER
/// than `SYSTEM_VISIBLE_ROWS`, so it is scrollable) running the real scroll
/// chain: keyboard nav, the mouse-wheel scroller, the scrollbar-drag applier,
/// and the page republish. No audio resources needed (dev toggles overflow).
fn scroll_app() -> App {
    let mut app = base_kaleidoscope_test_app();
    app.add_message::<bevy::input::mouse::MouseWheel>();
    crate::menu::test_support::add_scroll_window(&mut app);
    app.add_message::<ambition_platformer2d::menu::MenuScrollDragged>();
    app.add_systems(
        Update,
        (
            kaleidoscope_focus_nav,
            kaleidoscope_scroll_wheel.run_if(kaleidoscope_menu_visible),
            kaleidoscope_apply_scroll_drag.run_if(kaleidoscope_menu_visible),
            cache_system_menu,
            republish_kaleidoscope_pages,
        )
            .chain(),
    );
    set_kaleidoscope_visible(&mut app, true);
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::System);
    crate::menu::test_support::menu_component_mut::<KaleidoscopeSystemNav>(app.world_mut())
        .open_entry = Some(SystemMenuEntryId::Developer);
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut()).focus =
        MenuFocus::System(0);
    spawn_kaleidoscope_test_player(&mut app);
    app.update();
    app
}

/// The live Developer row count for the scroll fixture (18 toggles + Back).
fn scroll_total_rows(app: &App) -> usize {
    let settings = app.world().resource::<UserSettings>();
    let dev = app
        .world()
        .resource::<ambition_platformer2d::dev_tools::dev_tools::DeveloperTools>();
    let dev_state = app
        .world()
        .resource::<ambition_platformer2d::dev_tools::DeveloperRuntimeState>();
    let ldtk_reload = app
        .world()
        .resource::<ambition_platformer2d::dev_tools::WorldSourceHotReload>();
    let backend = *app.world().resource::<InventoryUiBackend>();
    let snap = dev_snapshot(DevToggleRead {
            abilities: None,
        dev,
        dev_state,
        ldtk_reload,
        backend,
        #[cfg(feature = "portal_render")]
        portal_effect: None,
        #[cfg(feature = "portal_render")]
        portal_camera: None,
        base_gravity: None,
        gravity_room: None,
        day_time: None,
    });
    let model = SystemMenuModel::build(settings, &RadioSnapshot::default(), &snap);
    system_rows(&model, Some(SystemMenuEntryId::Developer)).len()
}

/// Feature D: the mouse wheel scrolls the System window (window_start) WITHOUT
/// moving the keyboard selection cursor.
#[test]
fn mouse_wheel_scrolls_window_not_selection() {
    let mut app = scroll_app();
    let total = scroll_total_rows(&app);
    assert!(
        total > SYSTEM_VISIBLE_ROWS,
        "fixture list must overflow: {total}"
    );

    let cursor_before =
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus;
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeScroll>(app.world())
            .system_window_start,
        None,
        "starts following the cursor (no override)"
    );

    // Wheel DOWN three notches (negative y = scroll down).
    for _ in 0..3 {
        crate::menu::test_support::wheel(&mut app, -1.0);
        app.update();
    }

    let scroll = crate::menu::test_support::menu_component::<KaleidoscopeScroll>(app.world())
        .system_window_start;
    assert_eq!(
        scroll,
        Some(3),
        "three wheel-down notches scroll the window to row 3"
    );
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus,
        cursor_before,
        "the wheel must NOT move the selection cursor (Feature D)"
    );
}

/// A finger dragged up the list scrolls the System window down by the rows it
/// travelled, and leaves the selection where it was. The touch layer folds the
/// drag into the menu frame; a phone has no wheel, so this is its only way to
/// reach the rows below the fold without the stick.
#[test]
fn a_finger_drag_scrolls_the_window_not_the_selection() {
    let mut app = scroll_app();
    assert!(scroll_total_rows(&app) > SYSTEM_VISIBLE_ROWS);
    let cursor_before =
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus;

    // Three rows of upward travel, as `fold_touch_gestures` reports it.
    {
        let mut frame = crate::menu::test_support::menu_frame_mut(app.world_mut());
        frame.scroll_y = -3.0;
        frame.drag_scroll_y = -3.0;
    }
    app.update();

    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeScroll>(app.world())
            .system_window_start,
        Some(3),
        "a drag up the screen moves the window down"
    );
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus,
        cursor_before,
        "a drag must not move the selection"
    );

    // And back down again, clamped at the top.
    {
        let mut frame = crate::menu::test_support::menu_frame_mut(app.world_mut());
        frame.scroll_y = 5.0;
        frame.drag_scroll_y = 5.0;
    }
    app.update();
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeScroll>(app.world())
            .system_window_start,
        Some(0)
    );
}

/// Feature C: applying a scrollbar drag fraction (the lib's neutral signal) moves
/// the window_start proportionally across the scrollable range.
#[test]
fn scrollbar_drag_fraction_sets_window_start_proportionally() {
    let mut app = scroll_app();
    let total = scroll_total_rows(&app);
    let max = system_max_window_start(total, SYSTEM_VISIBLE_ROWS);
    assert!(max > 0, "fixture must be scrollable");

    let cursor_before =
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus;

    // Drag to the BOTTOM of the track (fraction 1.0) -> window_start == max.
    crate::menu::test_support::scroll_drag(&mut app, 1.0);
    app.update();
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeScroll>(app.world())
            .system_window_start,
        Some(max),
        "fraction 1.0 scrolls to the bottom (Feature C)"
    );

    // Drag to the MIDDLE (fraction 0.5) -> ~half the range.
    crate::menu::test_support::scroll_drag(&mut app, 0.5);
    app.update();
    let expected_mid = (0.5 * max as f32).round() as usize;
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeScroll>(app.world())
            .system_window_start,
        Some(expected_mid),
        "fraction 0.5 maps to the middle of the range"
    );
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus,
        cursor_before,
        "a scrollbar drag does not move the selection cursor"
    );
}

/// Feature C/D: a keyboard move after a wheel/drag scroll CLEARS the override so
/// the window snaps back to following the selection cursor.
#[test]
fn keyboard_nav_clears_the_scroll_override() {
    let mut app = scroll_app();
    // Establish an override via a wheel notch.
    crate::menu::test_support::wheel(&mut app, -1.0);
    app.update();
    assert!(
        crate::menu::test_support::menu_component::<KaleidoscopeScroll>(app.world())
            .system_window_start
            .is_some(),
        "wheel set an override"
    );

    // A DOWN keypress moves the cursor and clears the override.
    let mut frame = MenuControlFrame::default();
    frame.down = true;
    crate::menu::test_support::set_menu_frame(app.world_mut(), frame);
    app.update();
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeScroll>(app.world())
            .system_window_start,
        None,
        "keyboard nav resumes cursor-follow scrolling (Features C/D)"
    );
}

// ---- Feature E: tap activates, drag-away cancels --------------------------

/// Build a control + fire a Press at `press_pos`, a Move at `move_pos`, then a
/// Release — exactly the mouse/touch sequence Bevy picking produces. Returns the
/// `KaleidoscopeSystemNav.open_entry` after, so the test can see whether the
/// release's drill-in action fired (activated) or was cancelled by a drag.
fn press_move_click(app: &mut App, press_pos: Vec2, move_pos: Vec2) -> Entity {
    let entity = spawn_control(
        app,
        MenuPageAction::OpenSystemEntry(SystemMenuEntryId::Video),
    );
    let loc = |p: Vec2| Location {
        target: NormalizedRenderTarget::None {
            width: 1,
            height: 1,
        },
        position: p,
    };
    app.world_mut().trigger(Pointer::new(
        PointerId::Mouse,
        loc(press_pos),
        Press {
            button: bevy::picking::pointer::PointerButton::Primary,
            hit: HitData::new(entity, 0.0, None, None),
            // bevy 0.19: consecutive-press counter; a single synthetic press is 1.
            count: 1,
        },
        entity,
    ));
    app.world_mut().trigger(Pointer::new(
        PointerId::Mouse,
        loc(move_pos),
        Move {
            hit: HitData::new(entity, 0.0, None, None),
            delta: move_pos - press_pos,
        },
        entity,
    ));
    app.world_mut().trigger(Pointer::new(
        PointerId::Mouse,
        loc(move_pos),
        Release {
            button: bevy::picking::pointer::PointerButton::Primary,
            hit: HitData::new(entity, 0.0, None, None),
        },
        entity,
    ));
    app.update();
    entity
}

/// Feature E: a clean tap (press + tiny move + release under the drag threshold)
/// ACTIVATES the control; a press + drag-away beyond the threshold CANCELS it.
#[test]
fn tap_activates_drag_away_cancels() {
    // Clean tap: tiny move -> drill into Video.
    let (mut app, _player) = click_app();
    // The control's drill-in action needs an active System page for the click
    // dispatch to resolve OpenSystemEntry against the live model.
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::System);
    press_move_click(&mut app, Vec2::new(10.0, 10.0), Vec2::new(12.0, 11.0));
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(app.world()).open_entry,
        Some(SystemMenuEntryId::Video),
        "a clean tap activates the control (Feature E)"
    );

    // Drag away: a large move past the threshold -> NO activation.
    let (mut app, _player) = click_app();
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::System);
    press_move_click(&mut app, Vec2::new(10.0, 10.0), Vec2::new(200.0, 200.0));
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(app.world()).open_entry,
        None,
        "a press-then-drag-away is cancelled, not activated (Feature E)"
    );
}

/// Spawn a real control carrying `action` and fire a `Pointer<Press>` on it
/// (arming the guard via the real press handler), returning its entity.
fn arm_press(app: &mut App, action: MenuPageAction) -> Entity {
    let entity = spawn_control(app, action);
    trigger_press(app, entity);
    app.update();
    entity
}

/// Fire a `Pointer<Release>` whose hit/target is `entity` (which may be despawned).
fn fire_release(app: &mut App, entity: Entity) {
    trigger_release(app, entity);
    app.update();
}

/// THE KEY TEST. The new release-dispatch path stores the action at PRESS time, so it survives
/// the rebuild: the release still equips the item.
#[test]
fn release_dispatch_survives_a_control_rebuild_between_press_and_release() {
    let (mut app, _player) = click_app();
    {
        let mut owned = app.world_mut().resource_mut::<OwnedItems>();
        owned.grant(ambition_platformer2d::items::test_item_catalog(), ambition_platformer2d::items::test_item("grapple"), 1);
    }
    crate::menu::test_support::active_pages_mut(app.world_mut())
        .active = Some(MenuPage::Items);
    app.update();
    assert!(
        crate::menu::effects::hand_of_primary_player(app.world_mut()) != Some(ambition_platformer2d::items::test_item("grapple")),
        "precondition: Blink not equipped yet"
    );

    // 1. Arm a press on the Blink control.
    let pressed = arm_press(&mut app, MenuPageAction::Equip(crate::menu::model::flat_cell("grapple"), ambition_platformer2d::items::test_item("grapple")));

    // 2. Simulate a face rebuild: despawn EVERY control (incl. the pressed one)
    //    and respawn a fresh one with a NEW entity id, exactly like the cube does
    //    on a hover-driven republish.
    {
        let to_despawn: Vec<Entity> = app
            .world_mut()
            .query_filtered::<Entity, With<AmbitionMenuControl<MenuPageAction>>>()
            .iter(app.world())
            .collect();
        for e in to_despawn {
            app.world_mut().entity_mut(e).despawn();
        }
        app.world_mut()
            .spawn(AmbitionMenuControl::<MenuPageAction> {
                kind: ambition_platformer2d::menu::MenuControlKind::OptionToggle,
                action: Some(MenuPageAction::Equip(crate::menu::model::flat_cell("grapple"), ambition_platformer2d::items::test_item("grapple"))),
                focus: ambition_platformer2d::menu::MenuFocusKey::default(),
            });
    }
    assert!(
        app.world().get_entity(pressed).is_err(),
        "the pressed entity is gone after the rebuild (this is what broke Pointer<Click>)"
    );

    // 3. Release on the now-DEAD pressed entity. The handler dispatches the action
    //    stored at press time, not the release entity — so it still equips.
    fire_release(&mut app, pressed);
    assert!(
        crate::menu::effects::hand_of_primary_player(app.world_mut()) == Some(ambition_platformer2d::items::test_item("grapple")),
        "release dispatches the action armed at press time even after the control \
         was despawned + respawned between press and release (the GUI mouse-click fix)"
    );
}

/// A plain press→release on a live control activates (the common case).
#[test]
fn press_then_release_equips_an_item() {
    let (mut app, _player) = click_app();
    {
        let mut owned = app.world_mut().resource_mut::<OwnedItems>();
        owned.grant(ambition_platformer2d::items::test_item_catalog(), ambition_platformer2d::items::test_item("grapple"), 1);
    }
    crate::menu::test_support::active_pages_mut(app.world_mut())
        .active = Some(MenuPage::Items);
    app.update();
    let entity = arm_press(&mut app, MenuPageAction::Equip(crate::menu::model::flat_cell("grapple"), ambition_platformer2d::items::test_item("grapple")));
    fire_release(&mut app, entity);
    assert!(
        crate::menu::effects::hand_of_primary_player(app.world_mut()) == Some(ambition_platformer2d::items::test_item("grapple")),
        "a clean press→release on an item control equips it"
    );
}

/// Build an app with the real lib cube plugin so `rebuild_cube_faces` spawns
/// REAL controls (with their `MenuVisualState`, `KaleidoscopeControlStyle`, and
/// HIDDEN `SelectionCorner` children), wire the sandbox focus writer + the lib
/// focus readers, publish the Items page with one owned item, and grant that item.
fn highlight_app(owned_item: Item) -> App {
    highlight_app_ordered(owned_item, true)
}

/// `writer_first = true` mirrors a correctly-ordered chain (writer before the
/// lib `Changed` readers). `writer_first = false` reproduces the REAL app's
/// hazard: the lib readers (added by the plugin as plain unordered `Update`
/// systems) can run BEFORE the sandbox writer, so the `Changed<MenuVisualState>`
/// the writer raises is consumed one frame too late — and the writer is
/// change-detection-gated, so it never re-raises it. The highlight never shows.
fn highlight_app_ordered(owned_item: Item, writer_first: bool) -> App {
    use ambition_menu_kaleidoscope::{sync_control_focus_visuals, sync_selection_corner_visuals};
    // The icon asset loads (`AssetServer::load`) need the IO task pool.
    bevy::tasks::IoTaskPool::get_or_init(Default::default);
    let mut app = App::new();

    app.add_plugins(bevy::asset::AssetPlugin::default());
    app.init_asset::<StandardMaterial>();
    app.init_asset::<Mesh>();
    app.init_asset::<Image>();
    app.add_plugins(bevy::state::app::StatesPlugin);
    app.init_state::<GameMode>();
    // Resources the host systems read.
    app.init_resource::<InventoryUiBackend>();

    app.init_resource::<ambition_platformer2d::input::SeatActiveDevices>();

    let mut owned = OwnedItems::default();
    owned.grant(
        ambition_platformer2d::items::test_item_catalog(),
        owned_item,
        1,
    );
    app.insert_resource(owned);
    // The catalog and the game's grid: a republish lays the cells out from them.
    app.insert_resource(ambition_platformer2d::items::test_item_catalog().clone());
    app.insert_resource(ambition_content::inventory_layout::InventoryGridLayout(crate::menu::model::flat_grid()));
    app.init_resource::<ambition_platformer2d::dev_tools::dev_tools::DeveloperTools>();
    app.init_resource::<ambition_platformer2d::dev_tools::DeveloperRuntimeState>();
    app.init_resource::<ambition_platformer2d::dev_tools::WorldSourceHotReload>();
    app.init_resource::<ambition_platformer2d::dev_tools::dev_tools::EditableMovementTuning>();
    app.init_resource::<UserSettings>();
    crate::menu::test_support::spawn_inventory_menu(&mut app, Default::default());
    app.add_systems(PostUpdate, crate::menu::lifecycle::aggregate_menu_pause);
    app.add_message::<ambition_platformer2d::sfx::OwnedSfxMessage>();
    *app.world_mut().resource_mut::<InventoryUiBackend>() = InventoryUiBackend::LunexKaleidoscope;
    crate::menu::test_support::inventory_state_mut(app.world_mut()).visible = true;

    // The lib's ring root that `rebuild_cube_faces` parents faces under. We spawn
    // it directly (the plugin's `setup_cube` would also add a Camera3d we don't
    // need headlessly).
    let menu = app
        .world_mut()
        .query_filtered::<Entity, With<ActiveMenuPages<MenuPage, MenuPageAction>>>()
        .single(app.world())
        .expect("one menu");
    app.world_mut().entity_mut(menu).insert((
        ambition_platformer2d::menu::AmbitionMenuRoot,
        ambition_menu_kaleidoscope::MenuRing,
        Transform::default(),
        Visibility::Visible,
    ));
    app.insert_resource(KaleidoscopeMenuConfig {
        draw_nav_arrows: false,
        pickable_controls: true,
        ..Default::default()
    });

    // Wire it like the REAL app does.
    app.add_systems(
        Update,
        ambition_menu_kaleidoscope::rebuild_cube_faces::<MenuPage, MenuPageAction>,
    );
    if writer_first {
        // The FIX: republish + the host focus writer run AFTER the lib rebuild (so
        // the writer always writes to the freshly (re)spawned controls), and the
        // lib `Changed` readers run AFTER the writer (so they see the flipped flags
        // the same frame). This is the ordering `install_kaleidoscope_menu` +
        // `KaleidoscopeMenuPlugin` declare on the real app.
        app.add_systems(
            Update,
            (
                cache_system_menu,
                republish_kaleidoscope_pages,
                kaleidoscope_sync_focus_visuals,
            )
                .chain()
                .after(ambition_menu_kaleidoscope::rebuild_cube_faces::<MenuPage, MenuPageAction>),
        );
        app.add_systems(
            Update,
            (sync_control_focus_visuals, sync_selection_corner_visuals)
                .after(kaleidoscope_sync_focus_visuals),
        );
    } else {
        // The highlight is dropped.
        app.add_systems(
            Update,
            (
                cache_system_menu,
                republish_kaleidoscope_pages,
                kaleidoscope_sync_focus_visuals,
            )
                .chain(),
        );
        app.add_systems(
            Update,
            (sync_control_focus_visuals, sync_selection_corner_visuals)
                .before(kaleidoscope_sync_focus_visuals),
        );
    }

    // Publish the Items page (one frame to spawn the controls/corners).
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::Items);
    let pages = build_inventory_pages(
        &ambition_platformer2d::items::Inventory::new(
            &app.world().resource::<OwnedItems>().clone(),
            None,
        ),
        ambition_platformer2d::items::test_item_catalog(), &crate::menu::model::flat_cells(),
        &ambition_platformer2d::items::EquippedItems::default(),
        MenuFocus::Item(owned_item.index()),
        &app.world().resource::<UserSettings>().clone(),
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
        0,
        None,
     crate::menu::model::InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()));
    crate::menu::test_support::active_pages_mut(app.world_mut())
        .replace_pages(pages, MenuPage::Items);
    app.update();
    app
}

/// The cube spawns every face's controls at once, so a control built `selected` (an equipped
/// item / active station) on a rotated-away face spawns with `focused` pre-set. We spawn two
/// controls with the SAME matching action — one marked `KaleidoscopeActiveFaceControl`, one not
/// — both pre-lit, and assert only the active-face one survives.
#[test]
fn highlight_resets_inactive_face_controls() {
    let item = ambition_platformer2d::items::test_item("portalgun");
    let mut app = base_kaleidoscope_test_app();
    app.add_systems(
        Update,
        (cache_system_menu, kaleidoscope_sync_focus_visuals).chain(),
    );
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::Items);
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut()).focus =
        MenuFocus::Item(item.index());

    let pre_lit = || MenuVisualState {
        focused: true,
        selected: true,
        ..Default::default()
    };
    let control = |with_marker: bool| {
        (
            AmbitionMenuControl::<MenuPageAction> {
                kind: ambition_platformer2d::menu::MenuControlKind::Action,
                action: Some(MenuPageAction::Equip(item.index(), item)),
                focus: ambition_platformer2d::menu::MenuFocusKey::default(),
            },
            pre_lit(),
            with_marker,
        )
    };
    // Active-face control (marked) — must stay lit; inactive (unmarked) — reset.
    let menu = crate::menu::test_support::menu_id(app.world());
    let (a_ctrl, a_vis, _) = control(true);
    let active = app
        .world_mut()
        .spawn((
            ambition_platformer2d::menu::MenuSurface(menu),
            a_ctrl,
            a_vis,
            KaleidoscopeActiveFaceControl,
        ))
        .id();
    let (i_ctrl, i_vis, _) = control(false);
    let inactive = app
        .world_mut()
        .spawn((
            ambition_platformer2d::menu::MenuSurface(menu),
            i_ctrl,
            i_vis,
        ))
        .id();

    app.update();

    assert!(
        app.world().get::<MenuVisualState>(active).unwrap().focused,
        "the active-face control matching the cursor stays highlighted"
    );
    assert!(
        !app.world()
            .get::<MenuVisualState>(inactive)
            .unwrap()
            .focused,
        "an inactive-face control (no marker) is reset, even though its action \
         matches the cursor focus — fixes the rotate 'flash'/stuck-lit highlight"
    );
}

/// REGRESSION pin: setting the cursor onto an owned item's focus must (a) flip
/// that control's `MenuVisualState.focused`, (b) make its `SelectionCorner`
/// children VISIBLE, and (c) leave a non-focused control's corners HIDDEN.
#[test]
fn cursor_focus_highlights_the_control_and_reveals_its_corners() {
    let item = ambition_platformer2d::items::test_item("portalgun");
    let mut app = highlight_app(item);
    set_focus_and_step(&mut app, item, 1);
    assert_highlight_visible(&mut app, item);
}

/// With the UN-ordered wiring (lib rebuild + `Changed` readers added as plain `Update` systems,
/// nothing ordering them against the host focus writer), that rebuild can run AFTER the writer
/// flipped the focus flag, wiping it — and the `Changed` readers run before the writer — so the
/// corners never show. The FIXED ordering (`cursor_focus_*`) keeps the writer after the rebuild and
/// the readers after the writer, so the highlight survives a same-frame republish.
#[test]
fn republish_during_focus_keeps_the_highlight_under_fixed_ordering() {
    let item = ambition_platformer2d::items::test_item("portalgun");

    // Fixed ordering: a republish on the focus frame must NOT drop the highlight.
    let mut fixed = highlight_app_ordered(item, /* writer_first */ true);
    force_republish_and_focus(&mut fixed, item);
    assert_highlight_visible(&mut fixed, item);

    // Do not assert the negative fixture: Bevy may still choose a lucky order in the
    // intentionally under-constrained schedule.
}

/// Set the cursor onto `item` AND force a host republish the same frame (bump the
/// page version so `rebuild_cube_faces` despawns+respawns the controls), then run
/// one frame — exactly the in-game hover / texture-load / inventory-change churn.
fn force_republish_and_focus(app: &mut App, item: Item) {
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut()).focus =
        MenuFocus::Item(item.index());
    // Mark the inventory changed so `republish_kaleidoscope_pages` rebuilds.
    app.world_mut().resource_mut::<OwnedItems>().set_changed();
    app.update();
}

/// Set the cursor onto `item`'s focus and run `frames` updates.
fn set_focus_and_step(app: &mut App, item: Item, frames: usize) {
    let focus = MenuFocus::Item(item.index());
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut()).focus =
        focus;
    for _ in 0..frames {
        app.update();
    }
}

/// Assert the highlight is visible for `item`: (a) its control's
/// `MenuVisualState.focused`, (b) its corners Visible, (c) others' corners Hidden.
fn assert_highlight_visible(app: &mut App, item: Item) {
    let focus = MenuFocus::Item(item.index());
    // Find the control whose action maps to the focused item.
    let active_page = MenuPage::Items;
    let model = SystemMenuModel::build(
        &app.world().resource::<UserSettings>().clone(),
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
    );
    let world = app.world_mut();
    let mut focused_control = None;
    let mut other_control = None;
    let mut q = world.query::<(
        Entity,
        &AmbitionMenuControl<MenuPageAction>,
        &MenuVisualState,
    )>();
    let rows: Vec<(Entity, bool, bool)> = q
        .iter(world)
        .filter_map(|(e, c, vis)| {
            let action = c.action?;
            let rows = system_rows_with_quality_prompt(&model, None, None);
            let f = focus_for_action(action, active_page, &rows);
            Some((e, f == focus, vis.focused))
        })
        .collect();
    for (e, is_focused, vis_focused) in rows {
        if is_focused {
            focused_control = Some((e, vis_focused));
        } else if other_control.is_none() {
            other_control = Some(e);
        }
    }
    let (focused_entity, vis_focused) =
        focused_control.expect("a control maps to the focused item");
    assert!(
        vis_focused,
        "(a) the focused control's MenuVisualState.focused must be true"
    );

    // (b) the focused control's selection corners are VISIBLE.
    let corners_visible = corner_visibilities(world, focused_entity);
    assert!(
        !corners_visible.is_empty(),
        "the focused control must have SelectionCorner children"
    );
    assert!(
        corners_visible.iter().all(|v| *v == Visibility::Visible),
        "(b) focused control's corners must be Visible, got {corners_visible:?}"
    );

    // (c) a non-focused control's corners stay HIDDEN.
    let other = other_control.expect("a non-focused control exists");
    let other_corners = corner_visibilities(world, other);
    assert!(
        other_corners.iter().all(|v| *v == Visibility::Hidden),
        "(c) non-focused control's corners must be Hidden, got {other_corners:?}"
    );
}

/// Collect the `Visibility` of the `SelectionCorner`-style children of a control.
/// Corners are the lib's hidden bracket meshes; identify them as children that are
/// neither text nor icon (they carry a `UiMeshPlane3d` + `Visibility` and no
/// `Text3d`). We match on the lib-set Name "selection corner".
fn corner_visibilities(world: &mut World, control: Entity) -> Vec<Visibility> {
    let children: Vec<Entity> = world
        .get::<Children>(control)
        .map(|c| c.iter().collect())
        .unwrap_or_default();
    children
        .into_iter()
        .filter(|&c| {
            world
                .get::<Name>(c)
                .map(|n| n.as_str() == "selection corner")
                .unwrap_or(false)
        })
        .filter_map(|c| world.get::<Visibility>(c).copied())
        .collect()
}

/// Proves the host's `kaleidoscope_render_needed` gate disables cube rendering
/// for Grid or settled-closed menus, while still allowing visible cube menus.
#[test]
fn render_set_is_gated_off_under_the_grid_backend() {
    #[derive(Resource, Default)]
    struct RenderRan(u32);

    fn build(backend: InventoryUiBackend, menu_visible: bool) -> App {
        let mut app = App::new();

        app.init_resource::<InventoryUiBackend>();
        app.init_resource::<RenderRan>();
        *app.world_mut().resource_mut::<InventoryUiBackend>() = backend;
        let mut ui_state = ambition_platformer2d::inventory_ui::InventoryUiState::default();
        ui_state.visible = menu_visible;
        crate::menu::test_support::spawn_inventory_menu(&mut app, ui_state);
        // Exactly the host's gating from `install_kaleidoscope_menu`.
        app.configure_sets(
            Update,
            KaleidoscopeRender.run_if(kaleidoscope_render_needed),
        );
        // A stand-in for the lib's cube render systems (rebuild/animate/fade…),
        // which all live in `KaleidoscopeRender`.
        app.add_systems(
            Update,
            (|mut ran: ResMut<RenderRan>| ran.0 += 1).in_set(KaleidoscopeRender),
        );
        app
    }

    let mut grid = build(InventoryUiBackend::Grid, true);
    grid.update();
    grid.update();
    assert_eq!(
        grid.world().resource::<RenderRan>().0,
        0,
        "cube render set must NOT run when the Grid backend is active"
    );

    let mut cube = build(InventoryUiBackend::LunexKaleidoscope, true);
    cube.update();
    cube.update();
    assert_eq!(
        cube.world().resource::<RenderRan>().0,
        2,
        "cube render set runs every frame while the cube menu is visible"
    );

    // P4b settle early-out: closed + no fade in flight = the set is skipped.
    let mut closed = build(InventoryUiBackend::LunexKaleidoscope, false);
    closed.update();
    closed.update();
    assert_eq!(
        closed.world().resource::<RenderRan>().0,
        0,
        "cube render set must NOT run when the menu is closed and settled"
    );
}

/// Lunex's layout sets run while the cube is open and sleep while it rests,
/// in both schedules lunex uses. The control: the same sets run with the cube
/// open.
#[test]
fn lunex_sleeps_while_the_cube_rests() {
    use ambition_menu_kaleidoscope::UiSystems;
    #[derive(Resource, Default)]
    struct Runs(u32);
    fn count_run(mut runs: ResMut<Runs>) {
        runs.0 += 1;
    }
    let runs = |menu_visible: bool| {
        let mut app = App::new();
        app.init_resource::<Runs>();
        app.insert_resource(InventoryUiBackend::LunexKaleidoscope);
        let mut ui_state = ambition_platformer2d::inventory_ui::InventoryUiState::default();
        ui_state.visible = menu_visible;
        crate::menu::test_support::spawn_inventory_menu(&mut app, ui_state);
        for set in [UiSystems::PreCompute, UiSystems::Compute, UiSystems::PostCompute] {
            app.add_systems(Update, count_run.in_set(set.clone()));
            app.add_systems(PostUpdate, count_run.in_set(set));
        }
        sleep_lunex_while_the_cube_rests(&mut app);
        app.update();
        app.world().resource::<Runs>().0
    };
    assert_eq!(runs(true), 6, "control: with the cube open each lunex set runs in both schedules");
    assert_eq!(runs(false), 0, "a lunex set ran while the cube rests");
}

/// Gate 6: the focused inventory item's verb resolves correctly
/// — the pure decision the provider publishes. A HELD item focus → "Equip"; a
/// consumable → "Use"; a page-turn / closed menu / absent roster / unowned slot →
/// None (the prompt then uses its generic verb).
#[test]
fn menu_confirm_label_resolves_the_focused_item_verb() {
    let gun_sword_idx = crate::menu::model::flat_cells().cell_of(ambition_platformer2d::items::test_item("gunsword")).unwrap();
    let cell_idx = crate::menu::model::flat_cells().cell_of(ambition_platformer2d::items::test_item("healthcell")).unwrap();
    assert!(
        ambition_platformer2d::items::test_item_catalog().held_item_id(ambition_platformer2d::items::test_item("gunsword")).is_some(),
        "Axe is a held item -> Equip"
    );
    assert!(
        ambition_platformer2d::items::test_item_catalog().held_item_id(ambition_platformer2d::items::test_item("healthcell")).is_none(),
        "HealthCell is a consumable -> Use"
    );

    let mut owned = OwnedItems::default();
    owned.grant(ambition_platformer2d::items::test_item_catalog(), ambition_platformer2d::items::test_item("gunsword"), 1);
    owned.grant(ambition_platformer2d::items::test_item_catalog(), ambition_platformer2d::items::test_item("healthcell"), 1);

    assert_eq!(
        menu_confirm_label(true, MenuFocus::Item(gun_sword_idx), Some(&ambition_platformer2d::items::Inventory::new(&owned, None)), ambition_platformer2d::items::test_item_catalog(), &crate::menu::model::flat_cells()).as_deref(),
        Some("Equip")
    );
    assert_eq!(
        menu_confirm_label(true, MenuFocus::Item(cell_idx), Some(&ambition_platformer2d::items::Inventory::new(&owned, None)), ambition_platformer2d::items::test_item_catalog(), &crate::menu::model::flat_cells()).as_deref(),
        Some("Use")
    );
    // A page-turn focus carries no item verb (must NOT mislabel slot 0).
    assert_eq!(
        menu_confirm_label(true, MenuFocus::EdgeLeft, Some(&ambition_platformer2d::items::Inventory::new(&owned, None)), ambition_platformer2d::items::test_item_catalog(), &crate::menu::model::flat_cells()),
        None
    );
    // Closed menu / absent roster / unowned slot -> None.
    assert_eq!(
        menu_confirm_label(false, MenuFocus::Item(gun_sword_idx), Some(&ambition_platformer2d::items::Inventory::new(&owned, None)), ambition_platformer2d::items::test_item_catalog(), &crate::menu::model::flat_cells()),
        None
    );
    assert_eq!(
        menu_confirm_label(true, MenuFocus::Item(gun_sword_idx), None, ambition_platformer2d::items::test_item_catalog(), &crate::menu::model::flat_cells()),
        None
    );
    assert_eq!(
        menu_confirm_label(
            true,
            MenuFocus::Item(cell_idx),
            Some(&ambition_platformer2d::items::Inventory::new(&OwnedItems::default(), None)),
            ambition_platformer2d::items::test_item_catalog()
        , &crate::menu::model::flat_cells()),
        None,
        "an unowned slot has no verb"
    );
}

// ---- Overlay camera contract ---------------------------------------------

#[derive(Component)]
struct UnrelatedCaptureCamera;

fn camera_active(app: &App, entity: Entity) -> bool {
    app.world()
        .get::<Camera>(entity)
        .expect("test camera should still exist")
        .is_active
}

/// Every camera the overlay contract touches: a live main gameplay camera, the
/// front HUD, an unrelated capture-style camera, and the (initially off) cube
/// camera, with the menu open and the fold at `amount`.
fn overlay_camera_app(amount: f32) -> (App, Entity, Entity, Entity, Entity) {
    use ambition_platformer2d::platformer::camera_layers::{FrontHudCamera, MainCamera};

    let mut app = App::new();
    app.init_resource::<InventoryUiBackend>();
    *app.world_mut().resource_mut::<InventoryUiBackend>() = InventoryUiBackend::LunexKaleidoscope;
    crate::menu::test_support::spawn_inventory_menu(
        &mut app,
        ambition_platformer2d::inventory_ui::InventoryUiState {
            visible: true,
            ..Default::default()
        },
    );
    let menu = crate::menu::test_support::menu_id(app.world());
    app.world_mut()
        .entity_mut(menu)
        .insert(ambition_menu_kaleidoscope::KaleidoscopeOpenState {
            amount,
            target: amount,
        });
    app.add_systems(Update, gate_kaleidoscope_menu);

    let main = app.world_mut().spawn((Camera::default(), MainCamera)).id();
    let front = app
        .world_mut()
        .spawn((Camera::default(), FrontHudCamera))
        .id();
    let capture = app
        .world_mut()
        .spawn((Camera::default(), UnrelatedCaptureCamera))
        .id();
    let cube = app
        .world_mut()
        .spawn((
            Camera {
                is_active: false,
                ..Default::default()
            },
            ambition_menu_kaleidoscope::KaleidoscopePauseCamera,
            ambition_platformer2d::menu::MenuSurface(menu),
        ))
        .id();
    (app, main, front, capture, cube)
}

/// The cube is an Option-1 TRANSPARENT OVERLAY: opening it activates the cube's
/// own camera and touches nothing else. The main gameplay camera keeps rendering
/// underneath (the scrim, not a camera handoff, supplies text contrast).
///
/// The actual open-menu frame cost was the per-frame face-rebuild churn, which the version-keyed
/// rebuild gate prevents; the world render underneath is the intended design and must stay.
#[test]
fn open_cube_leaves_the_main_gameplay_camera_active() {
    let (mut app, main, front, capture, cube) = overlay_camera_app(1.0);
    app.update();

    assert!(
        camera_active(&app, main),
        "the live world keeps rendering under the transparent cube overlay"
    );
    assert!(
        camera_active(&app, cube),
        "cube camera turns on with the fold"
    );
    assert!(
        camera_active(&app, front),
        "front HUD keeps its own routing"
    );
    assert!(
        camera_active(&app, capture),
        "portal/offscreen-style cameras are outside the gate entirely"
    );
}

/// Closing past the fold cutoff turns the cube camera back off — and still
/// touches no other camera's routing, so the world never flickers on a close.
#[test]
fn closing_cube_toggles_only_the_cube_camera() {
    let (mut app, main, front, capture, cube) = overlay_camera_app(1.0);
    app.update();
    assert!(camera_active(&app, cube));

    crate::menu::test_support::inventory_state_mut(app.world_mut()).visible = false;
    {
        let mut open = crate::menu::test_support::menu_component_mut::<
            ambition_menu_kaleidoscope::KaleidoscopeOpenState,
        >(app.world_mut());
        open.amount = 0.0;
        open.target = 0.0;
    }
    app.update();

    assert!(!camera_active(&app, cube), "cube camera turns back off");
    assert!(
        camera_active(&app, main),
        "main camera routing was never touched"
    );
    assert!(
        camera_active(&app, front),
        "front HUD routing was never touched"
    );
    assert!(
        camera_active(&app, capture),
        "capture routing was never touched"
    );
}

#[test]
fn game_cube_configuration_overlays_the_live_world_camera() {
    let config = game_kaleidoscope_config();
    assert!(
        !config.camera_clears,
        "overlay contract: the cube camera must NOT clear — the live world renders underneath"
    );
    assert!(
        !config.camera_starts_active,
        "the host gate still owns when the cube camera becomes active"
    );
}

/// A rebind row arms first; only a subsequent press becomes the binding.
/// The confirm press remains `just_pressed` for the whole frame, so capture must
/// wait for the settle boundary.
#[test]
fn arming_a_rebind_does_not_capture_the_key_that_armed_it() {
    use ambition_platformer2d::input::{InputParticipant, SeatBindings};
    use bevy::input::ButtonInput;
    use bevy::prelude::KeyCode;

    let mut app = App::new();

    app.init_resource::<SeatBindings>();
    crate::menu::test_support::spawn_inventory_menu(&mut app, ambition_platformer2d::inventory_ui::InventoryUiState { visible: true, ..default() });
    app.init_resource::<UserSettings>();
    app.init_resource::<ButtonInput<KeyCode>>();
    app.add_systems(
        Update,
        (
            ambition_platformer2d::input::publish_seat_bindings,
            super::capture_armed_rebind,
        )
            .chain(),
    );
    app.world_mut().spawn((
        InputParticipant::primary(),
        ambition_input_opinions::recipe(ambition_platformer2d::input::PresetId::ArrowsZxc).build(),
        ambition_input_opinions::recipe(ambition_platformer2d::input::PresetId::ArrowsZxc),
    ));
    app.update();

    let jump = ambition_platformer2d::input::verbs::JUMP;
    let action = ambition_platformer2d::input::action_name(&jump);

    // Arm the row WITH the confirm key still down, exactly as a real select does.
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::Enter);
    crate::menu::test_support::menu_component_mut::<RebindCapture>(app.world_mut()).arm(jump);
    app.update();
    assert!(
        app.world()
            .resource::<UserSettings>()
            .controls
            .binding_overrides
            .is_empty(),
        "the key that armed the row is not the new binding"
    );

    // The NEXT frame's press is.
    {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.clear();
        keys.press(KeyCode::F13);
    }
    app.update();
    let settings = app.world().resource::<UserSettings>();
    let overrides = &settings.controls.binding_overrides;
    assert_eq!(overrides.len(), 1, "one press, one override");
    assert_eq!(overrides[0].action, action);
    assert_eq!(
        overrides[0].control,
        ambition_platformer2d::input::OverrideControl::Key(KeyCode::F13),
        "and it is the key the player actually pressed"
    );
    assert!(
        crate::menu::test_support::menu_component::<RebindCapture>(app.world())
            .armed()
            .is_none(),
        "the arm is consumed, so the next key press is not a second rebind"
    );
}

// ---- System model churn ----------------------------------------------------

/// An open System face with nobody touching it builds its model ONCE.
///
/// `cache_system_menu` runs every visible frame; the model it builds is the
/// whole settings IR plus a string per row. The gate is a VALUE comparison of
/// its inputs (settings, radio, dev, pending quality, drill state), so a dirty
/// change tick on `UserSettings` — which navigation systems produce every frame
/// through `ResMut` — must not count as a change, and a real value edit must.
#[test]
fn an_idle_system_face_builds_its_model_once() {
    let mut app = base_kaleidoscope_test_app();
    app.add_systems(
        Update,
        (cache_system_menu, republish_kaleidoscope_pages).chain(),
    );
    set_kaleidoscope_visible(&mut app, true);
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::System);

    for _ in 0..30 {
        app.world_mut().resource_mut::<UserSettings>().set_changed();
        app.update();
    }
    let builds =
        crate::menu::test_support::menu_component::<CachedSystemMenu>(app.world()).model_builds;
    assert_eq!(
        builds, 1,
        "thirty idle frames on the System face built the model {builds} times — \
         the cache is rebuilding on something other than a value change"
    );

    // A real settings edit is a change.
    {
        let mut settings = app.world_mut().resource_mut::<UserSettings>();
        settings.video.show_fps = !settings.video.show_fps;
    }
    app.update();
    assert_eq!(
        crate::menu::test_support::menu_component::<CachedSystemMenu>(app.world()).model_builds,
        2,
        "a settings VALUE change rebuilds the model exactly once"
    );
    app.update();
    assert_eq!(
        crate::menu::test_support::menu_component::<CachedSystemMenu>(app.world()).model_builds,
        2,
        "and the frame after it is idle again"
    );
}

/// ⭐⭐ THE HOVER MAY READ THE CACHE, AND IT MUST GET THE SAME ANSWER.
///
/// `kaleidoscope_pointer_move` rebuilt the WHOLE settings IR — a `String` per
/// label, description and value, plus both snapshots — on every mouse move
/// across a System control, to resolve one row index. D-CUBE-CHURN closed around
/// that and recorded it as larger than either allocation the row had named.
///
/// ⛔ THE ROW ALSO NAMED WHY IT IS NOT A BARE CACHE SWAP: `cache.rows` is
/// populated ONLY while the System face is active, and a System action stays
/// reachable off it, so an unguarded substitution "resolves every such hover to
/// `MenuFocus::System(0)`". Both arms are here, because the equivalence alone
/// would pass on a build that had thrown the guard away.
#[test]
fn the_cached_rows_resolve_a_system_action_exactly_as_a_fresh_model_does() {
    let mut app = base_kaleidoscope_test_app();
    app.add_systems(Update, cache_system_menu);
    set_kaleidoscope_visible(&mut app, true);
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::System);
    app.update();

    let open_entry =
        crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(app.world()).open_entry;
    let cache = crate::menu::test_support::menu_component::<CachedSystemMenu>(app.world());
    assert!(
        cache.rows_are_current_for(open_entry),
        "the System face is active and the cache ran, so its rows are the ones a \
         hover may read — without this the fast path never engages and the test \
         below proves nothing",
    );
    assert!(
        !cache.rows.is_empty(),
        "an empty row list makes every `focus_for_action` answer collapse to the \
         same index, which is the failure this guard exists for",
    );

    // ⛔ A ROW PAST THE FIRST, deliberately. `focus_for_action` falls back to
    // `MenuFocus::System(0)` for a row it cannot find, so an action that lives at
    // index zero cannot tell "resolved correctly" from "collapsed to the
    // fallback" — which is the exact failure the row warned about.
    let (index, action) = cache
        .rows
        .iter()
        .enumerate()
        .skip(1)
        .find_map(|(index, row)| match row {
            SystemRow::Entry(id) => Some((index, MenuPageAction::OpenSystemEntry(*id))),
            _ => None,
        })
        .expect("a System page publishes an entry row past the first");

    let from_cache = focus_for_action(action, MenuPage::System, &cache.rows);
    assert_eq!(
        from_cache,
        MenuFocus::System(index),
        "the cached rows resolved to the fallback rather than the row the action \
         actually sits on",
    );
    let fresh_rows = {
        let settings = app.world().resource::<UserSettings>().clone();
        let quality =
            crate::menu::test_support::menu_component::<VisualQualityConfirmState>(app.world())
                .pending();
        let model = crate::menu::model::system_menu_model_with_pending_quality(
            &settings,
            &cache.radio,
            &cache.dev,
            quality,
        );
        system_rows_with_quality_prompt(&model, open_entry, quality)
    };
    let from_fresh = focus_for_action(action, MenuPage::System, &fresh_rows);
    assert_eq!(
        from_cache, from_fresh,
        "the cached rows resolved a System action differently from a freshly \
         built model, so the hover fast path answers a different question from \
         the one it replaced",
    );

    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::Items);
    app.update();
    let cache = crate::menu::test_support::menu_component::<CachedSystemMenu>(app.world());
    assert!(cache.rows_are_current_for(open_entry));
    assert_eq!(focus_for_action(action, MenuPage::System, &cache.rows), from_fresh);

}

fn cube_mode(app: &App) -> GameMode {
    *app.world().resource::<State<GameMode>>().get()
}

fn cube_is_open(app: &App) -> bool {
    crate::menu::test_support::inventory_state(app.world())
        .visible
}

/// One press and its release: the routing acts on the rising edge.
fn cube_press(app: &mut App, f: fn(&mut MenuControlFrame)) {
    let mut frame = MenuControlFrame::default();
    f(&mut frame);
    crate::menu::test_support::set_menu_frame(app.world_mut(), frame);
    app.update();
    crate::menu::test_support::set_menu_frame(app.world_mut(), MenuControlFrame::default());
    app.update();
}

/// `Q75`: Start during a conversation opens the cube on the System face and
/// pauses the world; closing returns to the conversation, not to gameplay.
#[test]
fn start_during_a_conversation_opens_the_cube_and_closes_back_to_it() {
    let mut app = open_app();
    app.world_mut()
        .resource_mut::<NextState<GameMode>>()
        .set(GameMode::Dialogue);
    app.update();
    cube_press(&mut app, |f| f.start = true);
    assert!(cube_is_open(&app), "Start opens the cube over the conversation");
    assert_eq!(active_page(&app), Some(MenuPage::System));
    assert_eq!(
        cube_mode(&app),
        GameMode::Paused,
        "the cube pauses the world, which a conversation need not stop"
    );
    cube_press(&mut app, |f| f.start = true);
    assert!(!cube_is_open(&app), "Start closes the cube");
    assert_eq!(cube_mode(&app), GameMode::Dialogue, "closing returns to the conversation");
}

/// `Q75`: the map and the inventory are faces of one cube. A face key turns the
/// open cube to its own face; pressed on its own face, it closes the cube.
#[test]
fn a_face_key_turns_the_open_cube_to_its_face_and_closes_it_from_there() {
    let mut app = open_app();
    cube_press(&mut app, |f| f.inventory = true);
    assert!(cube_is_open(&app));
    assert_eq!(active_page(&app), Some(MenuPage::Items));
    cube_press(&mut app, |f| f.map = true);
    assert!(cube_is_open(&app), "the map key over the inventory turns, it does not close");
    assert_eq!(active_page(&app), Some(MenuPage::Map));
    cube_press(&mut app, |f| f.inventory = true);
    assert!(cube_is_open(&app), "the inventory key over the map turns, it does not close");
    assert_eq!(active_page(&app), Some(MenuPage::Items));
    cube_press(&mut app, |f| f.inventory = true);
    assert!(!cube_is_open(&app), "the inventory key on its own face closes the cube");
    cube_press(&mut app, |f| f.map = true);
    assert_eq!(active_page(&app), Some(MenuPage::Map));
    cube_press(&mut app, |f| f.map = true);
    assert!(!cube_is_open(&app), "the map key on its own face closes the cube");
}

/// The host's cube wears the colours its `menu_look.ron` states (`cube`), not
/// the renderer's own. The shipped file states the renderer's colours today,
/// so this is checked by an edited file.
#[test]
fn the_cube_wears_what_the_host_file_states() {
    let file = crate::menu::model::menu_look().cube;
    let look = game_kaleidoscope_config().look;
    let colour = |[r, g, b, a]: [f32; 4]| Color::srgba(r, g, b, a);
    assert_eq!(look.selected, colour(file.selected), "the control under the cursor");
    assert_eq!(look.scrollbar_track, colour(file.scrollbar_track), "a scroll bar's track");
    assert_eq!(look, cube_look(&file), "each colour of the cube");
}

/// The platform's pause (the app went to the background) opens the cube on the
/// System face and pauses the world; another request leaves it open.
#[test]
fn a_platform_pause_opens_the_cube_and_keeps_it_open() {
    let mut app = open_app();
    app.world_mut()
        .write_message(ambition_platformer2d::game_shell::PauseRequested);
    app.update();
    app.update();
    assert!(cube_is_open(&app), "the platform's pause opens the cube");
    assert_eq!(active_page(&app), Some(MenuPage::System));
    assert_eq!(cube_mode(&app), GameMode::Paused);
    app.world_mut()
        .write_message(ambition_platformer2d::game_shell::PauseRequested);
    app.update();
    assert!(cube_is_open(&app), "a request is not a toggle");
}

#[test]
fn each_menu_caches_and_publishes_its_own_system_page_without_idle_churn() {
    use ambition_platformer2d::input::ParticipantId;
    use ambition_platformer2d::inventory_ui::{InventoryMenu, InventoryUiState};
    let mut app = base_kaleidoscope_test_app();
    app.add_systems(
        Update,
        (cache_system_menu, republish_kaleidoscope_pages)
            .chain()
            .after(menu_action_activated),
    );
    let first = crate::menu::test_support::menu_id(app.world());
    app.world_mut()
        .get_mut::<InventoryUiState>(first)
        .unwrap()
        .visible = true;
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::System);
    app.world_mut()
        .get_mut::<KaleidoscopeSystemNav>(first)
        .unwrap()
        .open_entry = Some(SystemMenuEntryId::Video);
    let mut pages = ActiveMenuPages::<MenuPage, MenuPageAction>::default();
    pages.active = Some(MenuPage::System);
    let second = app
        .world_mut()
        .spawn((
            crate::menu::MenuInstance,
            InventoryMenu {
                owner: ParticipantId::SECONDARY,
            },
            InventoryUiState {
                visible: true,
                ..Default::default()
            },
            pages,
            KaleidoscopeSystemNav {
                open_entry: Some(SystemMenuEntryId::Audio), ..default()
            },
        ))
        .id();
    app.update();
    let versions = [first, second].map(|menu| {
        app.world()
            .get::<ActiveMenuPages<MenuPage, MenuPageAction>>(menu)
            .unwrap()
            .version
    });
    for _ in 0..4 {
        app.update();
    }
    for (menu, version) in [first, second].into_iter().zip(versions) {
        assert_eq!(
            app.world()
                .get::<CachedSystemMenu>(menu)
                .unwrap()
                .model_builds,
            1
        );
        assert_eq!(
            app.world()
                .get::<ActiveMenuPages<MenuPage, MenuPageAction>>(menu)
                .unwrap()
                .version,
            version
        );
    }
    app.world_mut()
        .get_mut::<KaleidoscopeSystemNav>(second)
        .unwrap()
        .open_entry = Some(SystemMenuEntryId::Controls);
    app.update();
    assert_eq!(
        app.world()
            .get::<CachedSystemMenu>(first)
            .unwrap()
            .model_builds,
        1
    );
    assert_eq!(
        app.world()
            .get::<CachedSystemMenu>(second)
            .unwrap()
            .model_builds,
        2
    );
    assert_eq!(
        app.world()
            .get::<ActiveMenuPages<MenuPage, MenuPageAction>>(first)
            .unwrap()
            .version,
        versions[0]
    );
    assert_ne!(
        app.world()
            .get::<ActiveMenuPages<MenuPage, MenuPageAction>>(second)
            .unwrap()
            .version,
        versions[1]
    );
    assert!(
        app.world()
            .get::<CachedSystemMenu>(first)
            .unwrap()
            .rows_are_current_for(Some(SystemMenuEntryId::Video))
    );
    assert!(
        app.world()
            .get::<CachedSystemMenu>(second)
            .unwrap()
            .rows_are_current_for(Some(SystemMenuEntryId::Controls))
    );
}

#[cfg(feature = "bevy_ui_menu")]
#[test]
fn two_seats_open_navigate_and_close_their_own_menus_with_one_pause() {
    use crate::menu::grid_backend::grid_menu_nav;
    use ambition_platformer2d::input::{ParticipantId, SeatMenuFrames};
    use ambition_platformer2d::inventory_ui::{InventoryMenu, InventoryUiState};
    for backend in [
        InventoryUiBackend::Grid,
        InventoryUiBackend::LunexKaleidoscope,
    ] {
        let mut app = base_kaleidoscope_test_app();
        app.insert_state(GameMode::Playing);
        app.insert_resource(backend);
        app.add_systems(
            Update,
            (
                crate::menu::lifecycle::route_menu_lifecycle,
                grid_menu_nav,
                kaleidoscope_focus_nav,
            )
                .chain()
                .before(menu_action_activated),
        );
        let first = crate::menu::test_support::menu_id(app.world());
        let second = app
            .world_mut()
            .spawn((
                crate::menu::MenuInstance,
                InventoryMenu {
                    owner: ParticipantId::SECONDARY,
                },
                ActiveMenuPages::<MenuPage, MenuPageAction>::default(),
            ))
            .id();
        let menus = [first, second];
        let tick = |app: &mut App, inputs: [MenuControlFrame; 2]| {
            let mut frames = app.world_mut().resource_mut::<SeatMenuFrames>();
            for (slot, input) in inputs.into_iter().enumerate() {
                frames.set(slot as u8, input);
            }
            app.update();
        };
        let neutral = MenuControlFrame::default();
        // The global shell frame cannot act on either participant's inventory.
        app.insert_resource(MenuControlFrame {
            start: true,
            select: true,
            back: true,
            ..neutral
        });
        tick(&mut app, [neutral; 2]);
        assert!(
            menus.into_iter().all(|menu| !app
                .world()
                .get::<InventoryUiState>(menu)
                .unwrap()
                .visible)
        );
        tick(
            &mut app,
            [
                neutral,
                MenuControlFrame {
                    start: true,
                    ..neutral
                },
            ],
        );
        assert!(!app.world().get::<InventoryUiState>(first).unwrap().visible);
        assert!(app.world().get::<InventoryUiState>(second).unwrap().visible);
        tick(
            &mut app,
            [
                neutral,
                MenuControlFrame {
                    start: true,
                    ..neutral
                },
            ],
        );
        assert!(
            app.world().get::<InventoryUiState>(second).unwrap().visible,
            "held Start cannot close the menu"
        );
        tick(
            &mut app,
            [
                MenuControlFrame {
                    start: true,
                    ..neutral
                },
                MenuControlFrame {
                    start: true,
                    ..neutral
                },
            ],
        );
        assert!(app.world().get::<InventoryUiState>(first).unwrap().visible);
        assert!(app.world().get::<InventoryUiState>(second).unwrap().visible);
        // The pause is voted in PostUpdate (`aggregate_menu_pause`) and taken
        // by the next update's state transition.
        tick(&mut app, [neutral; 2]);
        assert_eq!(
            *app.world().resource::<State<GameMode>>().get(),
            GameMode::Paused
        );
        tick(
            &mut app,
            [MenuControlFrame {
                inventory: true,
                ..neutral
            }; 2],
        );
        for menu in menus {
            assert_eq!(
                app.world()
                    .get::<ActiveMenuPages<MenuPage, MenuPageAction>>(menu)
                    .unwrap()
                    .active,
                Some(MenuPage::Items)
            );
        }
        tick(
            &mut app,
            [
                MenuControlFrame {
                    right: true,
                    ..neutral
                },
                MenuControlFrame {
                    down: true,
                    ..neutral
                },
            ],
        );
        assert_eq!(
            app.world()
                .get::<KaleidoscopeCursor>(first)
                .unwrap()
                .focus(),
            MenuFocus::Item(1)
        );
        assert_eq!(
            app.world()
                .get::<KaleidoscopeCursor>(second)
                .unwrap()
                .focus(),
            MenuFocus::Item(crate::menu::model::DEFAULT_COLUMNS)
        );
        assert!(!app.world().resource::<SeatMenuFrames>().for_seat(0).right);
        assert!(!app.world().resource::<SeatMenuFrames>().for_seat(1).down);
        tick(
            &mut app,
            [
                MenuControlFrame {
                    back: true,
                    ..neutral
                },
                neutral,
            ],
        );
        tick(&mut app, [neutral; 2]);
        assert!(!app.world().get::<InventoryUiState>(first).unwrap().visible);
        assert!(app.world().get::<InventoryUiState>(second).unwrap().visible);
        // The pause is unanimous: one seat that closes its menu resumes the
        // game for both (`aggregate_menu_pause`), while the other's stays open.
        assert_eq!(
            *app.world().resource::<State<GameMode>>().get(),
            GameMode::Playing
        );
        tick(
            &mut app,
            [
                neutral,
                MenuControlFrame {
                    back: true,
                    ..neutral
                },
            ],
        );
        tick(&mut app, [neutral; 2]);
        assert!(
            menus.into_iter().all(|menu| !app
                .world()
                .get::<InventoryUiState>(menu)
                .unwrap()
                .visible)
        );
        assert_eq!(
            *app.world().resource::<State<GameMode>>().get(),
            GameMode::Playing
        );
    }
}

#[test]
fn each_cubes_camera_and_scrim_follow_its_own_fold() {
    use ambition_menu_kaleidoscope::{KaleidoscopeOpenState, KaleidoscopePauseCamera};
    use ambition_platformer2d::input::ParticipantId;
    use ambition_platformer2d::inventory_ui::{InventoryMenu, InventoryUiState};
    use ambition_platformer2d::menu::MenuSurface;
    let mut app = App::new();
    app.insert_resource(InventoryUiBackend::LunexKaleidoscope);
    app.add_systems(
        Update,
        (gate_kaleidoscope_menu, fade_kaleidoscope_scrim).chain(),
    );
    let menus = [ParticipantId::PRIMARY, ParticipantId::SECONDARY].map(|owner| {
        app.world_mut()
            .spawn((
                crate::menu::MenuInstance,
                InventoryMenu { owner },
                InventoryUiState {
                    visible: true,
                    ..default()
                },
                KaleidoscopeOpenState {
                    amount: 1.0,
                    target: 1.0,
                },
            ))
            .id()
    });
    let cameras = menus.map(|menu| {
        app.world_mut()
            .spawn((
                KaleidoscopePauseCamera,
                MenuSurface(menu),
                Camera::default(),
            ))
            .id()
    });
    let scrims = menus.map(|menu| {
        app.world_mut()
            .spawn((
                KaleidoscopeScrim,
                MenuSurface(menu),
                BackgroundColor(Color::NONE),
            ))
            .id()
    });
    app.update();
    assert!(cameras
        .into_iter()
        .all(|camera| camera_active(&app, camera)));
    app.world_mut()
        .get_mut::<InventoryUiState>(menus[0])
        .unwrap()
        .visible = false;
    app.world_mut()
        .get_mut::<KaleidoscopeOpenState>(menus[0])
        .unwrap()
        .amount = 0.0;
    app.update();
    assert!(!camera_active(&app, cameras[0]));
    assert!(camera_active(&app, cameras[1]));
    assert_eq!(
        app.world()
            .get::<BackgroundColor>(scrims[0])
            .unwrap()
            .0
            .alpha(),
        0.0
    );
    assert!(
        app.world()
            .get::<BackgroundColor>(scrims[1])
            .unwrap()
            .0
            .alpha()
            > 0.0
    );
    assert_eq!(
        app.world()
            .get::<KaleidoscopeOpenState>(menus[0])
            .unwrap()
            .target,
        0.0
    );
    assert_eq!(
        app.world()
            .get::<KaleidoscopeOpenState>(menus[1])
            .unwrap()
            .target,
        1.0
    );
}


#[test]
fn wheel_scrolls_only_the_visible_menu_under_the_mouse() {
    use ambition_platformer2d::input::ParticipantId;
    use ambition_platformer2d::inventory_ui::{InventoryMenu, InventoryUiState};
    use crate::menu::regions::MenuRegion;
    let mut app = scroll_app();
    let first = crate::menu::test_support::menu_id(app.world());
    let window = app.world_mut().query_filtered::<Entity, With<bevy::window::PrimaryWindow>>()
        .single(app.world()).unwrap();
    app.world_mut().get_mut::<MenuRegion>(first).unwrap().0 =
        Some(Rect::from_corners(Vec2::ZERO, Vec2::new(640.0, 720.0)));
    let mut cursor = KaleidoscopeCursor::default();
    cursor.mark_keyboard(MenuFocus::System(0));
    let second = app.world_mut().spawn((
        crate::menu::MenuInstance,
        InventoryMenu { owner: ParticipantId::SECONDARY },
        InventoryUiState { visible: true, ..default() },
        ActiveMenuPages::<MenuPage, MenuPageAction> { active: Some(MenuPage::System), ..default() },
        KaleidoscopeSystemNav { open_entry: Some(SystemMenuEntryId::Developer), ..default() },
        cursor,
        MenuRegion(Some(Rect::from_corners(Vec2::new(640.0, 0.0), Vec2::new(1280.0, 720.0)))),
    )).id();
    crate::menu::test_support::wheel(&mut app, -1.0);
    app.update();
    assert_eq!(app.world().get::<KaleidoscopeScroll>(first).unwrap().system_window_start, Some(1));
    assert_eq!(app.world().get::<KaleidoscopeScroll>(second).unwrap().system_window_start, None);
    app.world_mut().get_mut::<Window>(window).unwrap().set_cursor_position(Some(Vec2::new(640.0, 100.0)));
    crate::menu::test_support::wheel(&mut app, -1.0);
    app.update();
    assert_eq!(app.world().get::<KaleidoscopeScroll>(first).unwrap().system_window_start, Some(1));
    assert_eq!(app.world().get::<KaleidoscopeScroll>(second).unwrap().system_window_start, Some(1));
    app.world_mut().resource_mut::<ambition_platformer2d::input::SeatMenuFrames>()
        .for_seat_mut(ParticipantId::SECONDARY.slot()).drag_scroll_y = -1.0;
    app.update();
    assert_eq!(app.world().get::<KaleidoscopeScroll>(first).unwrap().system_window_start, Some(1));
    assert_eq!(app.world().get::<KaleidoscopeScroll>(second).unwrap().system_window_start, Some(2));
    app.world_mut().resource_mut::<ambition_platformer2d::input::SeatMenuFrames>()
        .for_seat_mut(ParticipantId::SECONDARY.slot()).drag_scroll_y = 0.0;
    app.world_mut().get_mut::<InventoryUiState>(second).unwrap().visible = false;
    crate::menu::test_support::wheel(&mut app, -1.0);
    app.update();
    assert_eq!(app.world().get::<KaleidoscopeScroll>(first).unwrap().system_window_start, Some(1));
    assert_eq!(app.world().get::<KaleidoscopeScroll>(second).unwrap().system_window_start, Some(2));
}


#[test]
fn each_menu_publishes_and_refreshes_its_owners_rebind_rows() {
    use ambition_platformer2d::input::{BindingRecipe, BindingOverride, BindingSources, OverrideControl, ParticipantId, SeatBindings};
    use ambition_platformer2d::inventory_ui::{InventoryMenu, InventoryUiState};
    let mut app = base_kaleidoscope_test_app();
    app.init_resource::<SeatBindings>();
    let first = crate::menu::test_support::menu_id(app.world());
    app.world_mut().get_mut::<InventoryUiState>(first).unwrap().visible = true;
    app.world_mut().get_mut::<ActiveMenuPages<MenuPage, MenuPageAction>>(first).unwrap().active = Some(MenuPage::System);
    app.world_mut().get_mut::<KaleidoscopeSystemNav>(first).unwrap().open_entry = Some(SystemMenuEntryId::Rebind);
    let second = app.world_mut().spawn((
        crate::menu::MenuInstance,
        InventoryMenu { owner: ParticipantId::SECONDARY },
        InventoryUiState { visible: true, ..default() },
        ActiveMenuPages::<MenuPage, MenuPageAction> { active: Some(MenuPage::System), ..default() },
        KaleidoscopeSystemNav { open_entry: Some(SystemMenuEntryId::Rebind), ..default() },
    )).id();
    crate::menu::test_support::spawn_binding_participant(&mut app, ParticipantId::PRIMARY,
        ambition_input_opinions::recipe(ambition_platformer2d::input::PresetId::ArrowsZxc).with_sources(BindingSources::KeyboardOnly));
    let mut recipe = ambition_input_opinions::gamepad_only();
    recipe.set_binding_override(BindingOverride { action: "Attack".into(), control: OverrideControl::Button(GamepadButton::North) });
    let person = crate::menu::test_support::spawn_binding_participant(&mut app, ParticipantId::SECONDARY, recipe);
    app.add_systems(Update, (ambition_platformer2d::input::rebuild_maps_from_recipes, ambition_platformer2d::input::publish_seat_bindings, cache_system_menu, republish_kaleidoscope_pages).chain());
    let labels = |app: &App, menu: Entity| {
        app.world().get::<ActiveMenuPages<MenuPage, MenuPageAction>>(menu).unwrap().pages.iter()
            .find(|page| page.id == MenuPage::System).unwrap().nodes.iter().filter_map(|node| {
                if let ambition_platformer2d::menu::MenuNode::Control { label, .. } = node { Some(label.clone()) } else { None }
            }).collect::<Vec<_>>()
    };
    app.update();
    app.update();
    assert!(labels(&app, first).iter().any(|label| label == "Attack: X"));
    assert!(labels(&app, second).iter().any(|label| label == "Attack: Y"));
    let versions = [first, second].map(|menu| app.world().get::<ActiveMenuPages<MenuPage, MenuPageAction>>(menu).unwrap().version);
    app.world_mut().get_mut::<BindingRecipe>(person).unwrap().set_binding_override(BindingOverride { action: "Attack".into(), control: OverrideControl::Button(GamepadButton::South) });
    app.update();
    assert!(labels(&app, second).iter().any(|label| label == "Attack: A"));
    assert_eq!(app.world().get::<ActiveMenuPages<MenuPage, MenuPageAction>>(first).unwrap().version, versions[0]);
    let updated = app.world().get::<ActiveMenuPages<MenuPage, MenuPageAction>>(second).unwrap().version;
    assert!(updated > versions[1]);
    let builds = [first, second].map(|menu| app.world().get::<CachedSystemMenu>(menu).unwrap().model_builds);
    for _ in 0..4 { app.update(); }
    assert_eq!(app.world().get::<ActiveMenuPages<MenuPage, MenuPageAction>>(second).unwrap().version, updated);
    assert_eq!([first, second].map(|menu| app.world().get::<CachedSystemMenu>(menu).unwrap().model_builds), builds);
}

#[test]
fn spatial_navigation_uses_the_current_inventory_layout() {
    let region = crate::menu::regions::MenuRegion(Some(Rect::from_corners(
        Vec2::ZERO, Vec2::new(400.0, 720.0))));
    for layout in [crate::menu::model::InventoryLayout::for_region(Some(&region)).for_cells(&crate::menu::model::flat_cells()),
        crate::menu::model::InventoryLayout::default().for_cells(&crate::menu::model::flat_cells())] {
        let right = layout.cols - 1;
        assert!(matches!(move_spatial(MenuFocus::Item(right), 1, 0, layout),
            SpatialMove::Focus(MenuFocus::EdgeRight)));
        assert!(matches!(move_spatial(MenuFocus::Item(0), 0, 1, layout),
            SpatialMove::Focus(MenuFocus::Item(index)) if index == layout.cols));
        assert!(matches!(move_spatial(MenuFocus::EdgeRight, -1, 0, layout),
            SpatialMove::Focus(MenuFocus::Item(index)) if index == right));
    }
}
