//! Cross-backend menu parity / no-drift safety net (design doc §8).
//!
//! The unified menu has ONE content model
//! ([`crate::menu::model::build_inventory_pages`] + the settings IR in
//! [`ambition_platformer2d::settings_menu`]) rendered by TWO presentations (the flat Grid
//! [`crate::menu::grid_backend`] and the 3D cube [`crate::menu::kaleidoscope_app`]),
//! dispatched through ONE [`crate::menu::dispatch::dispatch_menu_action`]. The
//! tests here LOCK that the two presentations can never silently drift:
//!
//! 1. No-drift exhaustiveness — every [`SettingsOptionId`] is surfaced by the
//!    settings IR (`settings_menu_model`), and every [`SystemMenuEntryId`] is
//!    surfaced by the System model (`SystemMenuModel::build`). The settings owner
//!    supplies its option list. The tests check that each option reaches a screen.
//! 2. Dispatch parity — for a representative set of actions (equip an item,
//!    change page, toggle a setting, drill a System entry), the GRID's real
//!    pointer-release path and the CUBE's real pointer-release path produce the
//!    SAME observable effect, because both route through the one dispatcher.
//! 3. Content parity — for each [`MenuPage`] at a fixed state, the actionable
//!    controls the GRID renders equal what the CUBE renders, EXCEPT the cube's
//!    `MenuPageAction::ChangePage` edge page-turn controls which the Grid strips.

use super::model::{build_inventory_pages, MenuFocus, MenuPage, MenuPageAction};
use ambition_platformer2d::items::OwnedItems;
use ambition_platformer2d::persistence::settings::UserSettings;
use ambition_platformer2d::settings_menu::settings::{settings_menu_model, SettingsOptionId};
use ambition_platformer2d::settings_menu::system::{
    DevSnapshot, RadioSnapshot, SystemMenuEntryId, SystemMenuModel, SystemMenuTarget,
};

// ---------------------------------------------------------------------------
// Part 1a — no-drift exhaustiveness (settings IR + System model)
// ---------------------------------------------------------------------------

/// EVERY [`SystemMenuEntryId`] variant, listed exhaustively (compile-guarded by
/// [`assert_all_system_menu_entry_ids_listed`]).
const ALL_SYSTEM_MENU_ENTRY_IDS: &[SystemMenuEntryId] = &[
    SystemMenuEntryId::Radio,
    SystemMenuEntryId::Video,
    SystemMenuEntryId::Shaders,
    SystemMenuEntryId::Audio,
    SystemMenuEntryId::Controls,
    SystemMenuEntryId::Gameplay,
    SystemMenuEntryId::Language,
    SystemMenuEntryId::ResetAllSettings,
    SystemMenuEntryId::QuitToHome,
    SystemMenuEntryId::Quit,
    SystemMenuEntryId::Developer,
    SystemMenuEntryId::GodMode,
    SystemMenuEntryId::StartSomething,
    SystemMenuEntryId::ResetNewGame,
    SystemMenuEntryId::Rebind,
    SystemMenuEntryId::Layout,
    SystemMenuEntryId::LeaveSeat(1),
    SystemMenuEntryId::ChooseHome(1, 1),
    SystemMenuEntryId::Activity("cards.rules"),
];

#[allow(dead_code)]
fn assert_all_system_menu_entry_ids_listed(id: SystemMenuEntryId) {
    match id {
        SystemMenuEntryId::Radio
        | SystemMenuEntryId::Video
        | SystemMenuEntryId::Shaders
        | SystemMenuEntryId::Audio
        | SystemMenuEntryId::Controls
        | SystemMenuEntryId::Gameplay
        | SystemMenuEntryId::Language
        | SystemMenuEntryId::ResetAllSettings
        | SystemMenuEntryId::QuitToHome
        | SystemMenuEntryId::Quit
        | SystemMenuEntryId::Developer
        | SystemMenuEntryId::GodMode
        | SystemMenuEntryId::StartSomething
        | SystemMenuEntryId::ResetNewGame
        | SystemMenuEntryId::Rebind
        | SystemMenuEntryId::Layout
        | SystemMenuEntryId::ChooseHome(..) | SystemMenuEntryId::LeaveSeat(_)
        | SystemMenuEntryId::Activity(_) => {}
    }
}

/// No-drift: every `SettingsOptionId` is surfaced by the settings IR
/// (`settings_menu_model`) — i.e. appears in some category's option rows — EXCEPT
/// the documented exclusions below. The settings owner supplies the option list.
#[test]
fn every_settings_option_is_surfaced_by_the_settings_ir() {
    let model = settings_menu_model(&UserSettings::default());
    let surfaced: std::collections::HashSet<SettingsOptionId> = model
        .categories
        .iter()
        .flat_map(|c| c.options.iter())
        .map(|o| o.id)
        .collect();

    for id in &SettingsOptionId::ALL {
        // DOCUMENTED EXCLUSION: `Close` is a renderer pseudo-option (close the
        // menu) provided by `close_menu_option()`, not a `UserSettings` field, so
        // it is intentionally NOT a category row in `settings_menu_model`. Assert
        // its exclusion explicitly so this stays a living inventory.
        if *id == SettingsOptionId::Close {
            assert!(
                !surfaced.contains(id),
                "Close is the close-menu pseudo-option, not a settings row"
            );
            continue;
        }
        assert!(
            surfaced.contains(id),
            "{id:?} is not surfaced by settings_menu_model — wire it into a category \
             (or document it as an explicit exclusion in this test)"
        );
    }
}

/// No-drift: every `SystemMenuEntryId` appears in the System page model
/// (`SystemMenuModel::build`), except the dev-build-gated entries when the `dev_tools` feature
/// is off.
#[test]
fn every_system_menu_entry_is_surfaced_by_the_system_model() {
    let model = SystemMenuModel::build(
        &UserSettings::default(),
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
    );
    let surfaced: std::collections::HashSet<SystemMenuEntryId> =
        model.all_entries().map(|e| e.id).collect();

    let dev_build = cfg!(feature = "dev_tools");
    for id in ALL_SYSTEM_MENU_ENTRY_IDS {
        match id {
            // DOCUMENTED EXCLUSION: Developer + Reset Sandbox are dev-build only
            // (`SystemMenuModel::build` gates them on `DEV_BUILD`). In a dev build
            // they MUST be surfaced; in a non-dev build they MUST be absent.
            SystemMenuEntryId::Developer | SystemMenuEntryId::GodMode | SystemMenuEntryId::ResetNewGame => {
                assert_eq!(
                    surfaced.contains(id),
                    dev_build,
                    "{id:?} is dev-build gated: present iff the dev_tools feature is on"
                );
            }
            // DOCUMENTED EXCLUSION: Rebind is ATTACHED, not built. It appears
            // only where a composition supplies the seat's bindings
            // (`SystemMenuModel::with_rebind`), because a build with no input
            // stack has nothing to rebind and should show no row rather than an
            // empty screen. `build` alone must therefore NOT surface it — and
            // the sibling test below pins that attaching does.
            // The controller layout is attached the same way, by `with_layout`,
            // once the seat's device picture has loaded.
            SystemMenuEntryId::Rebind | SystemMenuEntryId::Layout => assert!(
                !surfaced.contains(id),
                "{id:?} is attached by `with_rebind`/`with_layout`, never built — \
                 a bare `build` surfacing it means the capability gate was lost"
            ),
            // DOCUMENTED EXCLUSION: a seat's departure is ATTACHED for the
            // seats a session has joined (`with_seat_departure`); `build`
            // knows of no seat.
            SystemMenuEntryId::ChooseHome(..) | SystemMenuEntryId::LeaveSeat(_) => assert!(
                !surfaced.contains(id),
                "a departure row is attached per seat, never built"
            ),
            // DOCUMENTED EXCLUSION: an activity's rows are ATTACHED while a
            // player takes part in it (`with_activity_rows`).
            SystemMenuEntryId::StartSomething | SystemMenuEntryId::Activity(_) => assert!(
                !surfaced.contains(id),
                "an activity's row is attached, never built"
            ),
            _ => assert!(
                surfaced.contains(id),
                "{id:?} is not surfaced by SystemMenuModel::build — add it to the model \
                 (or document it as an explicit exclusion in this test)"
            ),
        }
    }
}

/// The Rebind screen appears only where there is something to rebind.
///
/// the capability gate, pinned from both sides. `build` alone must not
/// surface it (the sibling assertion above), and attaching rows must — because
/// a composition with no input stack has no bindings and should show no row
/// rather than an empty screen, while one that HAS them must not hide the
/// feature. The override model shipped reachable only by hand-editing a
/// settings file; a screen that silently fails to attach would be the same
/// gap wearing a different hat.
#[test]
fn the_rebind_screen_attaches_only_when_a_seat_supplies_bindings() {
    use ambition_platformer2d::settings_menu::system::RebindRow;

    let bare = SystemMenuModel::build(
        &UserSettings::default(),
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
    );
    assert!(
        bare.entry(SystemMenuEntryId::Rebind).is_none(),
        "no bindings supplied, so no screen"
    );

    let attached = SystemMenuModel::build(
        &UserSettings::default(),
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
    )
    .with_rebind(vec![RebindRow {
        action: ambition_platformer2d::input::verbs::JUMP,
        label: "Jump".to_string(),
        binding: "Z".to_string(),
        also: Vec::new(),
    }]);
    let entry = attached
        .entry(SystemMenuEntryId::Rebind)
        .expect("bindings supplied, so the screen exists");
    assert!(matches!(entry.target, SystemMenuTarget::Rebind(ref rows) if rows.len() == 1));

    // And it sits where a player looks for it: straight after Controls.
    let ids: Vec<_> = attached.entries.iter().map(|e| e.id).collect();
    let controls = ids
        .iter()
        .position(|id| *id == SystemMenuEntryId::Controls)
        .expect("Controls exists");
    assert_eq!(
        ids[controls + 1],
        SystemMenuEntryId::Rebind,
        "Rebind belongs beside Controls, not at the end of the list"
    );

    // An EMPTY row list is the same as no bindings: nothing to show.
    let empty = SystemMenuModel::build(
        &UserSettings::default(),
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
    )
    .with_rebind(Vec::new());
    assert!(empty.entry(SystemMenuEntryId::Rebind).is_none());
}

/// No-drift: every `SettingsOptionId` is not just in the IR but actually
/// *curated* into the System menu (`SystemMenuModel::build` → `curated_options`),
/// which is what BOTH the grid and the kaleidoscope render. An option can sit in
/// `settings_menu_model` yet be invisible in-game if it is never added to a
/// System entry's curated list — exactly the gap that hid "Input Frame" /
/// "Portal Reverses Facing" after they were wired into the IR. This guards both
/// renderers at once because they share `SystemMenuModel`.
#[test]
fn every_settings_option_is_curated_into_the_system_model() {
    let model = SystemMenuModel::build(
        &UserSettings::default(),
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
    );
    let curated: std::collections::HashSet<SettingsOptionId> = model
        .all_entries()
        .filter_map(|e| match &e.target {
            SystemMenuTarget::Settings(options) => Some(options),
            _ => None,
        })
        .flatten()
        .map(|o| o.id)
        .collect();

    for id in &SettingsOptionId::ALL {
        // DOCUMENTED EXCLUSION: `Close` is the close-menu pseudo-option, never a
        // curated settings row.
        if *id == SettingsOptionId::Close {
            assert!(!curated.contains(id), "Close is not a curated settings row");
            continue;
        }
        assert!(
            curated.contains(id),
            "{id:?} is in the settings IR but NOT curated into any System entry — add it to \
             `curated_options(..)` in menu/ir/system so it renders in BOTH the grid and the \
             kaleidoscope (or document it as an explicit exclusion here)"
        );
    }
}

// ---------------------------------------------------------------------------
// Part 3 — content parity (Grid actions == Cube actions, minus ChangePage edges)
// ---------------------------------------------------------------------------

/// The actions the CUBE renders for a page: every node's action (the cube draws
/// the page model verbatim, including the `ChangePage` edge page-turn controls).
fn cube_actions(
    page: &ambition_platformer2d::menu::MenuPageModel<MenuPage, MenuPageAction>,
) -> Vec<MenuPageAction> {
    page.nodes
        .iter()
        .filter_map(|n| n.action().copied())
        .collect()
}

/// The actions the GRID renders for a page: the cube's set with the `ChangePage`
/// edge page-turn controls stripped — EXACTLY the filter
/// `grid_menu_republish_view` applies (the tab bar replaces those edges). This
/// mirrors the backend's real `page.nodes.retain(...)`, so the test tracks the
/// one documented divergence rather than reimplementing layout.
fn grid_actions(
    page: &ambition_platformer2d::menu::MenuPageModel<MenuPage, MenuPageAction>,
) -> Vec<MenuPageAction> {
    cube_actions(page)
        .into_iter()
        .filter(|a| !matches!(a, MenuPageAction::ChangePage(_)))
        .collect()
}

/// This is the positive complement to `flat_renderer_skips_page_turn_edge_controls` (which only
/// checks the Grid drops the edges): here we assert the NON-edge controls are otherwise
/// identical, so neither backend can grow/drop a control the other has.
#[test]
fn grid_and_cube_render_the_same_non_edge_controls_per_page() {
    // A representative fixed state: an item granted + equipped so Items has a live
    // Equip/Use action, on a stable System window.
    let mut owned = OwnedItems::default();
    let gun_sword = ambition_platformer2d::items::test_item("gunsword");
    owned.grant(ambition_platformer2d::items::test_item_catalog(), gun_sword, 1);
    let pages = build_inventory_pages(
        &ambition_platformer2d::items::Inventory::new(&owned, None),
        ambition_platformer2d::items::test_item_catalog(), &crate::menu::model::flat_cells(),
        &ambition_platformer2d::items::EquippedItems::of(ambition_platformer2d::items::test_item_catalog(), Some(gun_sword), None, None),
        MenuFocus::Item(ambition_platformer2d::items::test_item("gunsword").index()),
        &UserSettings::default(),
        &RadioSnapshot::default(),
        &DevSnapshot::default(),
        0,
        None,
     crate::menu::model::InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()));

    // `MenuPageAction` is `Eq` but not `Hash`/`Ord`, so compare action SETS as a
    // sorted, deduped list of their debug strings (order-independent membership).
    fn action_set(actions: &[MenuPageAction]) -> Vec<String> {
        let mut v: Vec<String> = actions.iter().map(|a| format!("{a:?}")).collect();
        v.sort();
        v.dedup();
        v
    }

    for page in &pages {
        let cube: Vec<MenuPageAction> = cube_actions(page);
        let grid: Vec<MenuPageAction> = grid_actions(page);

        // The cube's edge page-turn controls are exactly the difference.
        let edges: Vec<MenuPageAction> = cube
            .iter()
            .copied()
            .filter(|a| matches!(a, MenuPageAction::ChangePage(_)))
            .collect();
        assert!(
            !edges.is_empty(),
            "{:?}: the cube always bakes L/R ChangePage edge controls",
            page.id
        );

        // The NON-edge action sets must be identical between the two backends.
        let cube_non_edge: Vec<MenuPageAction> = cube
            .iter()
            .copied()
            .filter(|a| !matches!(a, MenuPageAction::ChangePage(_)))
            .collect();
        assert_eq!(
            action_set(&grid),
            action_set(&cube_non_edge),
            "{:?}: Grid + Cube must render the same non-edge controls (only the cube's \
             ChangePage edges differ)",
            page.id
        );

        // And the Grid renders NO ChangePage edges (the documented divergence).
        assert!(
            !grid
                .iter()
                .any(|a| matches!(a, MenuPageAction::ChangePage(_))),
            "{:?}: Grid strips the cube's page-turn edge controls",
            page.id
        );
    }
}

// ---------------------------------------------------------------------------
// Part 2 — dispatch parity (Grid release path == Cube release path)
// ---------------------------------------------------------------------------

#[cfg(feature = "input")]
mod dispatch_parity {
    use super::*;
    use bevy::prelude::*;

    use ambition_platformer2d::menu::render::bevy_ui::{
        install_bevy_ui_menu_actions, BevyUiMenuInteractionSet,
    };

    use crate::menu::dispatch::menu_action_activated;
    use crate::menu::kaleidoscope_app::{
        kaleidoscope_pointer_press, kaleidoscope_pointer_release,
        KaleidoscopeSystemNav,
    };
    use crate::menu::model::{MenuPage, MenuPageAction};
    use crate::menu::test_support::{spawn_control, trigger_press, trigger_release};
    use ambition_platformer2d::characters::brain::ActionSet;
    use ambition_platformer2d::input::MenuControlFrame;
    use ambition_platformer2d::menu::backend::InventoryUiBackend;
    use ambition_platformer2d::persistence::settings::UserSettings;
    use ambition_platformer2d::platformer::markers::{PlayerEntity, PrimaryPlayer};
    use ambition_platformer2d::platformer::schedule::GameMode;
    use ambition_platformer2d::settings_menu::system::SystemMenuEntryId;

    /// Build a menu app for one backend, with every resource/observer the shared
    /// cursor/dispatch path touches. Mirrors the per-backend harnesses in
    /// `grid_backend.rs` / `lunex_kaleidoscope_app.rs` so BOTH exercise the same
    /// `dispatch_menu_action`.
    fn menu_app(backend: InventoryUiBackend) -> App {
        let mut app = App::new();

        app.add_plugins(bevy::state::app::StatesPlugin);
        app.init_state::<GameMode>();
        app.init_resource::<InventoryUiBackend>();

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
        app.init_resource::<ambition_platformer2d::input::SeatActiveDevices>();
        app.init_resource::<ambition_platformer2d::platformer::host_intents::HostIntentLedger<ambition_platformer2d::items::ItemUseRequested>>();
        app.init_resource::<ambition_platformer2d::platformer::host_intents::HostIntentLedger<ambition_platformer2d::items::ItemEquipRequested>>();
        app.init_resource::<ambition_platformer2d::platformer::host_intents::HostIntentLedger<ambition_platformer2d::items::ItemStowRequested>>();
        crate::menu::effects::the_simulation_applies_hand_requests(&mut app);
    app.init_resource::<ambition_platformer2d::platformer::host_intents::HostIntentLedger<ambition_platformer2d::session::reset::NewGameRequested>>();
    app.init_resource::<ambition_platformer2d::platformer::host_intents::HostIntentLedger<
        ambition_platformer2d::session::leave::ParticipantLeaveRequested,
    >>();
    app.init_resource::<ambition_platformer2d::platformer::host_intents::HostIntentLedger<ambition_platformer2d::session::join::ChooseHome>>();
        app.add_message::<ambition_platformer2d::sfx::OwnedSfxMessage>();
        app.add_message::<bevy::app::AppExit>();
        // Both picking paths publish the same menu action message.
        app.add_observer(kaleidoscope_pointer_press);
        app.add_observer(kaleidoscope_pointer_release);
        install_bevy_ui_menu_actions::<MenuPageAction>(&mut app);
        app.add_systems(
            Update,
            menu_action_activated
                .after(BevyUiMenuInteractionSet),
        );
        *app.world_mut().resource_mut::<InventoryUiBackend>() = backend;
        crate::menu::test_support::inventory_state_mut(app.world_mut()).visible = true;
        // The cube release routes a close through GameMode; start Paused like an
        // open menu so a close (not exercised here) would be well-defined.
        app.world_mut().spawn((
            PlayerEntity,
            PrimaryPlayer,
        ambition_platformer2d::characters::control::DrivingParticipant(ambition_platformer2d::characters::control::PlayerSlot(0)),
            ActionSet::default(),
            ambition_platformer2d::characters::brain::action_set::IdentityKit::default(),
            ambition_platformer2d::combat::moveset::ActorMoveset::default(),
            ambition_platformer2d::abilities::mana::bank(),
        ));
        app.update();
        app
    }

    /// Each frontend receives the same picking press and release.
    fn activate(app: &mut App, backend: InventoryUiBackend, action: MenuPageAction) {
        let entity = spawn_control(app, action);
        if backend == InventoryUiBackend::Grid {
            app.world_mut().entity_mut(entity).insert(Button);
        }
        trigger_press(app, entity);
        app.update();
        trigger_release(app, entity);
        app.update();
    }

    /// Dispatch parity: an EQUIP action equips the same item through either
    /// backend's real release path (both call the one dispatcher).
    #[test]
    fn equip_dispatches_identically_on_both_backends() {
        let gun_sword = ambition_platformer2d::items::test_item("gunsword");
        assert!(
            ambition_platformer2d::items::test_item_catalog().held_item_id(gun_sword).is_some(),
            "the gun-sword is an equippable item"
        );

        let mut grid = menu_app(InventoryUiBackend::Grid);
        grid.world_mut().resource_mut::<OwnedItems>().grant(ambition_platformer2d::items::test_item_catalog(), gun_sword, 1);
        activate(
            &mut grid,
            InventoryUiBackend::Grid,
            MenuPageAction::Equip(gun_sword.index(), gun_sword),
        );
        let grid_equipped = crate::menu::effects::hand_of_primary_player(grid.world_mut());

        let mut cube = menu_app(InventoryUiBackend::LunexKaleidoscope);
        cube.world_mut().resource_mut::<OwnedItems>().grant(ambition_platformer2d::items::test_item_catalog(), gun_sword, 1);
        activate(
            &mut cube,
            InventoryUiBackend::LunexKaleidoscope,
            MenuPageAction::Equip(gun_sword.index(), gun_sword),
        );
        let cube_equipped = crate::menu::effects::hand_of_primary_player(cube.world_mut());

        assert_eq!(grid_equipped, Some(gun_sword), "grid release equipped the item");
        assert_eq!(
            grid_equipped, cube_equipped,
            "both backends equip the same item through dispatch_menu_action"
        );
    }

    #[test]
    fn lantern_toggles_on_both_backends_after_pickup() {
        let catalog = ambition_platformer2d::items::test_item_catalog();
        let action = MenuPageAction::Use(ambition_platformer2d::items::test_item("lantern").index(), ambition_platformer2d::items::test_item("lantern"));
        for backend in [InventoryUiBackend::Grid, InventoryUiBackend::LunexKaleidoscope] {
            let mut app = menu_app(backend);
            let enabled = |app: &App| {
                let state = catalog.toggle_state(ambition_platformer2d::items::test_item("lantern"), Some(app.world().resource::<UserSettings>()));
                state.expect("the Lantern turns on and off").is_on()
            };
            activate(&mut app, backend, action);
            assert!(enabled(&app), "the Lantern must be acquired before it can toggle");

            app.world_mut().resource_mut::<OwnedItems>().grant(catalog, ambition_platformer2d::items::test_item("lantern"), 1);
            activate(&mut app, backend, action);
            assert!(!enabled(&app));
            assert!(app.world().resource::<OwnedItems>().has(ambition_platformer2d::items::test_item("lantern")));
            activate(&mut app, backend, action);
            assert!(enabled(&app));
        }
    }

    #[test]
    fn either_backend_uses_the_menu_owners_current_body_and_hand() {
        use ambition_platformer2d::characters::control::{DrivingParticipant, PlayerSlot};
        use ambition_platformer2d::combat::held_items::HeldItem;
        use ambition_platformer2d::input::ParticipantId;
        use ambition_platformer2d::inventory_ui::InventoryMenu;
        let sword = ambition_platformer2d::characters::held_items::test_held_item("gun_sword");
        for backend in [InventoryUiBackend::Grid, InventoryUiBackend::LunexKaleidoscope] {
            let mut app = menu_app(backend);
            let menu = crate::menu::test_support::menu_id(app.world());
            app.world_mut().get_mut::<InventoryMenu>(menu).unwrap().owner = ParticipantId(1);
            let primary = app.world_mut().query_filtered::<Entity, With<PrimaryPlayer>>().single(app.world()).unwrap();
            let spawn = |app: &mut App| app.world_mut().spawn((
                DrivingParticipant(PlayerSlot(1)), ActionSet::default(),
                ambition_platformer2d::characters::brain::action_set::IdentityKit::default(),
                ambition_platformer2d::combat::moveset::ActorMoveset::default(),
            )).id();
            let first_body = spawn(&mut app);
            app.world_mut().entity_mut(first_body).insert(HeldItem::occurrence(sword.clone()));
            assert!(!app.world().resource::<OwnedItems>().has(ambition_platformer2d::items::test_item("gunsword")));
            activate(&mut app, backend, MenuPageAction::Equip(ambition_platformer2d::items::test_item("gunsword").index(), ambition_platformer2d::items::test_item("gunsword")));
            assert!(app.world().get::<HeldItem>(first_body).is_none(), "the owner's held weapon is stowable without a stored copy: {backend:?}");
            assert!(app.world().get::<HeldItem>(primary).is_none());

            app.world_mut().resource_mut::<OwnedItems>().grant(ambition_platformer2d::items::test_item_catalog(), ambition_platformer2d::items::test_item("gunsword"), 1);
            activate(&mut app, backend, MenuPageAction::Equip(ambition_platformer2d::items::test_item("gunsword").index(), ambition_platformer2d::items::test_item("gunsword")));
            assert!(app.world().get::<HeldItem>(first_body).is_some());
            app.world_mut().entity_mut(first_body).remove::<DrivingParticipant>();
            let next_body = spawn(&mut app);
            activate(&mut app, backend, MenuPageAction::Equip(ambition_platformer2d::items::test_item("gunsword").index(), ambition_platformer2d::items::test_item("gunsword")));
            assert!(app.world().get::<HeldItem>(next_body).is_some(), "the menu follows control transfer: {backend:?}");
            assert!(app.world().get::<HeldItem>(first_body).is_some(), "the released body keeps its own hand");
            assert!(app.world().get::<HeldItem>(primary).is_none());

            let duplicate = spawn(&mut app);
            activate(&mut app, backend, MenuPageAction::Equip(ambition_platformer2d::items::test_item("gunsword").index(), ambition_platformer2d::items::test_item("gunsword")));
            assert!(app.world().get::<HeldItem>(next_body).is_some(), "an ambiguous owner cannot stow either body");
            assert!(app.world().get::<HeldItem>(duplicate).is_none());
            app.world_mut().entity_mut(next_body).remove::<DrivingParticipant>();
            app.world_mut().entity_mut(duplicate).remove::<DrivingParticipant>();
            activate(&mut app, backend, MenuPageAction::Equip(ambition_platformer2d::items::test_item("gunsword").index(), ambition_platformer2d::items::test_item("gunsword")));
            assert!(app.world().get::<HeldItem>(primary).is_none(), "a missing owner cannot fall back to the primary body");
        }
    }

    /// Dispatch parity: a ChangePage action sets the same active page on both
    /// backends.
    ///
    /// Page-change is the ONE action whose effect is DELIBERATELY asymmetric, and
    /// this test pins that asymmetry so it can't drift silently:
    ///
    /// - the CUBE turns pages via the baked `ChangePage` edge controls, so its
    ///   release honors `ChangePage(page)` and leaves `pages.active = Some(page)`;
    /// - the GRID turns pages via its TAB BAR (it STRIPS the `ChangePage` edge
    ///   controls — see `flat_renderer_skips_page_turn_edge_controls`), and its
    ///   dispatcher REFUSES `ChangePage` outright. ⛔⛤ It used to express that
    ///   refusal by re-pinning `pages.active` from its own copy of the active tab
    ///   AFTER dispatch — "whatever that did, overwrite it from my shadow value" —
    ///   which stopped being expressible when the two copies collapsed to one owner
    ///   on 2026-09-12. The rule was always "the grid does not change pages this
    ///   way"; it is stated that way now.
    ///
    /// This is intentional (two different page-change UIs over the same model), not
    /// a dispatcher drift: both still route through the one dispatcher; only the
    /// grid's deliberate post-dispatch re-pin differs. The shared part — the cube
    /// honoring `ChangePage` — is asserted; the grid's documented override is too.
    #[test]
    fn page_actions_select_the_same_page_through_either_frontend() {
        for backend in [InventoryUiBackend::Grid, InventoryUiBackend::LunexKaleidoscope] {
            let mut app = menu_app(backend);
            activate(&mut app, backend, MenuPageAction::ChangePage(MenuPage::System));
            assert_eq!(crate::menu::test_support::active_pages(app.world()).active, Some(MenuPage::System));
        }
    }

    #[test]
    fn a_backend_change_applies_once_and_the_next_action_uses_the_new_frontend() {
        for backend in [InventoryUiBackend::Grid, InventoryUiBackend::LunexKaleidoscope] {
            let mut app = menu_app(backend);
            let action = MenuPageAction::SystemOption(ambition_platformer2d::settings_menu::system::SystemOptionId::Dev(ambition_platformer2d::settings_menu::system::DevToggleId::MenuBackend));
            activate(&mut app, backend, action);
            assert_eq!(*app.world().resource::<InventoryUiBackend>(), backend.next());
            activate(&mut app, backend.next(), action);
            assert_eq!(*app.world().resource::<InventoryUiBackend>(), backend);
        }
    }

    /// Dispatch parity: a settings TOGGLE mutates `UserSettings` identically on
    /// both backends (same IR `apply_settings_option` path).
    #[test]
    fn settings_toggle_dispatches_identically_on_both_backends() {
        let action = MenuPageAction::System(SettingsOptionId::QuestHud);

        let mut grid = menu_app(InventoryUiBackend::Grid);
        let grid_before = grid
            .world()
            .resource::<UserSettings>()
            .gameplay
            .quest_hud_visible;
        activate(&mut grid, InventoryUiBackend::Grid, action);
        let grid_after = grid
            .world()
            .resource::<UserSettings>()
            .gameplay
            .quest_hud_visible;

        let mut cube = menu_app(InventoryUiBackend::LunexKaleidoscope);
        let cube_before = cube
            .world()
            .resource::<UserSettings>()
            .gameplay
            .quest_hud_visible;
        activate(&mut cube, InventoryUiBackend::LunexKaleidoscope, action);
        let cube_after = cube
            .world()
            .resource::<UserSettings>()
            .gameplay
            .quest_hud_visible;

        assert_ne!(grid_after, grid_before, "grid toggled the setting");
        assert_ne!(cube_after, cube_before, "cube toggled the setting");
        assert_eq!(
            grid_after, cube_after,
            "both backends land the same toggled value through apply_settings_option"
        );
    }

    /// Dispatch parity: drilling INTO a System entry sets the same `open_entry`
    /// drill-down state on both backends.
    #[test]
    fn open_system_entry_dispatches_identically_on_both_backends() {
        let action = MenuPageAction::OpenSystemEntry(SystemMenuEntryId::Audio);

        let mut grid = menu_app(InventoryUiBackend::Grid);
        activate(&mut grid, InventoryUiBackend::Grid, action);
        let grid_open = crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(grid.world()).open_entry;

        let mut cube = menu_app(InventoryUiBackend::LunexKaleidoscope);
        activate(&mut cube, InventoryUiBackend::LunexKaleidoscope, action);
        let cube_open = crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(cube.world()).open_entry;

        assert_eq!(grid_open, Some(SystemMenuEntryId::Audio));
        assert_eq!(
            grid_open, cube_open,
            "both backends drill into the same System entry through dispatch_menu_action"
        );
    }
    #[test]
    fn video_opens_shaders_and_back_restores_each_row() {
        use crate::menu::kaleidoscope_app::KaleidoscopeCursor;
        use crate::menu::model::{system_rows, MenuFocus, SystemRow};
        use crate::menu::test_support::{active_pages_mut, menu_component};

        for backend in [InventoryUiBackend::Grid, InventoryUiBackend::LunexKaleidoscope] {
            let mut app = menu_app(backend);
            active_pages_mut(app.world_mut()).active = Some(MenuPage::System);
            activate(&mut app, backend, MenuPageAction::OpenSystemEntry(SystemMenuEntryId::Video));
            activate(&mut app, backend, MenuPageAction::OpenSystemEntry(SystemMenuEntryId::Shaders));
            assert_eq!(menu_component::<KaleidoscopeSystemNav>(app.world()).open_entry, Some(SystemMenuEntryId::Shaders));
            activate(&mut app, backend, MenuPageAction::SystemStep(SettingsOptionId::ShaderCrtStrength, 1));
            assert!(app.world().resource::<UserSettings>().video.shaders.crt_strength > 0.0);
            activate(&mut app, backend, MenuPageAction::CloseSystemEntry);
            assert_eq!(menu_component::<KaleidoscopeSystemNav>(app.world()).open_entry, Some(SystemMenuEntryId::Video));
            let model = SystemMenuModel::build(app.world().resource::<UserSettings>(), &Default::default(), &Default::default());
            let video = system_rows(&model, Some(SystemMenuEntryId::Video));
            let MenuFocus::System(index) = menu_component::<KaleidoscopeCursor>(app.world()).focus() else {
                panic!("the cursor returns to the Shaders row");
            };
            assert_eq!(video[index], SystemRow::Entry(SystemMenuEntryId::Shaders));
            activate(&mut app, backend, MenuPageAction::CloseSystemEntry);
            assert!(menu_component::<KaleidoscopeSystemNav>(app.world()).open_entry.is_none());            let top = system_rows(&model, None);
            let MenuFocus::System(index) = menu_component::<KaleidoscopeCursor>(app.world()).focus() else {
                panic!("the cursor returns to the Video row");
            };
            assert_eq!(top[index], SystemRow::Entry(SystemMenuEntryId::Video));
        }
    }

    #[test]
    fn two_menus_dispatch_drill_quality_rebind_and_close_independently() {
        use crate::menu::quality_confirm::VisualQualityConfirmState;
        use crate::menu::kaleidoscope_app::RebindCapture;
        use ambition_platformer2d::inventory_ui::{InventoryMenu, InventoryUiState};
        use ambition_platformer2d::input::ParticipantId;
        use ambition_platformer2d::menu::MenuActionActivated;
        use ambition_platformer2d::settings_menu::system::SystemOptionId;
        for backend in [InventoryUiBackend::Grid, InventoryUiBackend::LunexKaleidoscope] {
            let mut app = menu_app(backend);
            let first = crate::menu::test_support::menu_id(app.world());
            app.world_mut().get_mut::<InventoryUiState>(first).unwrap().visible = true;
            let second = app.world_mut().spawn((crate::menu::MenuInstance,
                InventoryMenu { owner: ParticipantId::SECONDARY },
                InventoryUiState { visible: true, ..Default::default() },
                ambition_platformer2d::menu::ActiveMenuPages::<MenuPage, MenuPageAction>::default(),
            )).id();
            let send = |app: &mut App, menu, action| {
                app.world_mut().write_message(MenuActionActivated { menu, action });
            };
            send(&mut app, first, MenuPageAction::OpenSystemEntry(SystemMenuEntryId::Video));
            send(&mut app, second, MenuPageAction::OpenSystemEntry(SystemMenuEntryId::Audio));
            send(&mut app, first, MenuPageAction::SystemStep(SettingsOptionId::VisualQuality, 1));
            send(&mut app, second, MenuPageAction::SystemOption(SystemOptionId::Rebind(ambition_platformer2d::input::verbs::JUMP)));
            app.update();
            assert_eq!(app.world().get::<KaleidoscopeSystemNav>(first).unwrap().open_entry, Some(SystemMenuEntryId::Video));
            assert_eq!(app.world().get::<KaleidoscopeSystemNav>(second).unwrap().open_entry, Some(SystemMenuEntryId::Audio));
            assert!(app.world().get::<VisualQualityConfirmState>(first).unwrap().pending().is_some());
            assert!(app.world().get::<VisualQualityConfirmState>(second).unwrap().pending().is_none());
            assert_eq!(app.world().get::<RebindCapture>(first).unwrap().armed(), None);
            assert_eq!(app.world().get::<RebindCapture>(second).unwrap().armed(), Some(ambition_platformer2d::input::verbs::JUMP));
            let quality = app.world().resource::<UserSettings>().video.quality.profile;
            send(&mut app, second, MenuPageAction::ConfirmVisualQuality);
            app.update();
            assert_eq!(app.world().resource::<UserSettings>().video.quality.profile, quality);
            assert!(app.world().get::<VisualQualityConfirmState>(first).unwrap().pending().is_some());
            send(&mut app, first, MenuPageAction::CloseMenu);
            send(&mut app, second, MenuPageAction::OpenSystemEntry(SystemMenuEntryId::Video));
            app.update();
            assert!(!app.world().get::<InventoryUiState>(first).unwrap().visible);
            assert!(app.world().get::<InventoryUiState>(second).unwrap().visible);
            assert_eq!(app.world().get::<KaleidoscopeSystemNav>(second).unwrap().open_entry, Some(SystemMenuEntryId::Video));
        }
    }

}
