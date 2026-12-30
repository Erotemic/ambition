use crate::menu::dispatch::menu_action_activated;
use super::*;
use crate::menu::model::{build_inventory_pages, system_rows, SystemRow, SYSTEM_VISIBLE_ROWS};
use ambition_platformer2d::characters::brain::ActionSet;
use ambition_platformer2d::items::Item;
use crate::menu::model::DEFAULT_COLUMNS;
use ambition_platformer2d::platformer::markers::{PlayerEntity, PrimaryPlayer};
use ambition_platformer2d::platformer::schedule::GameMode;
use ambition_platformer2d::settings_menu::settings::SettingsOptionId;
use ambition_platformer2d::settings_menu::system::{SystemMenuEntryId, SystemMenuModel};

/// What the primary player's HAND holds, as the catalog sees it (I1): the fact
/// the menu used to read off `OwnedItems::equipped`.
fn equipped_in_hand(app: &mut App) -> Option<Item> {
    crate::menu::effects::hand_of_primary_player(app.world_mut())
}

// ⛔⛤ **`backend_switch_carries_the_active_page` WAS DELETED WITH THE SYSTEM IT
// TESTED (2026-09-12), AND IT WAS THE SAME WRONG-PARTY SHAPE AS THE PARITY ARM
// BELOW IT.** It did `app.add_systems(Update, sync_menu_page_across_backend_switch)`
// and asserted THE BRIDGE WORKED — not that a person switching backend lands on
// the page they were on. With `ActiveMenuPages.active` as the sole owner there is
// no bridge: both backends read the field the other wrote, so the landing is true
// by construction and the deletion IS the guard.
//
// ⚠ THE BEHAVIOUR IS STILL WITNESSED, which is the only thing that makes deleting
// a guard honest — by the arms that assert WHICH TAB THE USER SEES AFTER INPUT
// (`open_shows_inventory_then_bumper_cycles_tabs_with_wraparound`,
// `bumper_reaches_system_tab`, `system_tab_left_right_never_turns_the_page`,
// `arrow_keys_navigate_to_and_activate_tabs`). None of them names a field, so all
// four moved to the surviving authority for free.

/// A minimal app wired with the Grid backend systems + every resource the
/// shared cursor/dispatch path touches. Mirrors the cube test harness so the
/// two backends exercise the same machinery.
fn grid_app() -> App {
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
    app.init_resource::<ambition_platformer2d::platformer::host_intents::HostIntentLedger<
        ambition_platformer2d::session::join::ChooseHome,
    >>();
    app.add_message::<ambition_platformer2d::sfx::OwnedSfxMessage>();
    app.add_message::<bevy::app::AppExit>();
    app.add_message::<ambition_platformer2d::game_shell::PauseRequested>();
    // nav PUBLISHES activations now, so a harness that registers nav without
    // the consumer would silently swallow every keyboard select — the exact
    // failure the one-event convergence exists to make impossible. Chained, so
    // an activation published this frame is dispatched this frame.
    app.add_message::<ambition_platformer2d::menu::MenuActionActivated<MenuPageAction>>();
    app.add_systems(
        Update,
        (crate::menu::lifecycle::route_menu_lifecycle, grid_menu_nav).chain(),
    );
    // registered ONCE, here, and pinned by ORDER rather than by chaining —
    // `render_app` builds on this harness, and re-registering the consumer there
    // gave the message two independent readers. Both dispatched, so a pointer
    // click equipped and then unequipped the same item and the test read `None`.
    app.add_systems(Update, menu_action_activated.after(grid_menu_nav));
    *app.world_mut().resource_mut::<InventoryUiBackend>() = InventoryUiBackend::Grid;
    app.world_mut().spawn((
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

fn set_frame(app: &mut App, f: impl FnOnce(&mut MenuControlFrame)) {
    let mut frame = crate::menu::test_support::menu_frame_mut(app.world_mut());
    *frame = MenuControlFrame::default();
    f(&mut frame);
}

/// ⭐ ONE LINE, AND NINETEEN CALL SITES NEVER NOTICED THE FACT MOVED. That is
/// what made the collapse safe: the behaviour arms ask which tab the user sees,
/// not which field holds it.
fn active_tab(app: &App) -> MenuPage {
    crate::menu::test_support::active_pages(app.world())
        .active
        .unwrap_or(MenuPage::Items)
}

fn is_open(app: &App) -> bool {
    crate::menu::test_support::inventory_state(app.world())
        .visible
}

/// The inventory key opens ON the Inventory tab; `page_right` bumper cycles
/// Inventory -> Map -> ... and wraps back to Inventory.
#[test]
fn open_shows_inventory_then_bumper_cycles_tabs_with_wraparound() {
    let mut app = grid_app();
    // Open via the inventory key → lands on Items (the entry→tab mapping).
    set_frame(&mut app, |f| f.inventory = true);
    app.update();
    assert!(is_open(&app), "inventory key opens the unified menu");
    assert_eq!(
        active_tab(&app),
        MenuPage::Items,
        "inventory key → Inventory tab"
    );

    set_frame(&mut app, |f| f.page_right = true);
    app.update();
    // MenuPage::ALL = [Items, Map, Quest, System]; +1 from Items = Map.
    assert_eq!(active_tab(&app), MenuPage::ALL[1]);
    // Cycle the whole ring and confirm wraparound returns to Items.
    for _ in 0..(MenuPage::ALL.len() - 1) {
        set_frame(&mut app, |f| f.page_right = true);
        app.update();
    }
    assert_eq!(active_tab(&app), MenuPage::Items, "wraps back to Inventory");
}

/// Static review 2026-12-24, S39: a shoulder button leaves the System page as a
/// click on a tab does, so a quality that was not confirmed is dropped.
#[test]
fn a_bumper_drops_a_quality_choice_that_was_not_confirmed() {
    use crate::menu::quality_confirm::VisualQualityConfirmState;
    let mut app = grid_app();
    set_frame(&mut app, |f| f.inventory = true);
    app.update();
    let menu = crate::menu::test_support::menu_id(app.world());
    for action in [
        MenuPageAction::OpenSystemEntry(SystemMenuEntryId::Video),
        MenuPageAction::SystemStep(SettingsOptionId::VisualQuality, 1),
    ] {
        app.world_mut().write_message(ambition_platformer2d::menu::MenuActionActivated { menu, action });
        app.update();
    }
    let pending = |app: &App| app.world().get::<VisualQualityConfirmState>(menu).unwrap().pending().is_some();
    assert!(pending(&app), "premise: the step waits for its answer");
    set_frame(&mut app, |f| f.page_right = true);
    app.update();
    assert!(!pending(&app), "the choice is still pending on another page");
}

/// `page_right` from Inventory reaches System (the settings tab) within the ring,
/// proving the bumper drives the System tab too.
#[test]
fn bumper_reaches_system_tab() {
    let mut app = grid_app();
    // Open on Items via the inventory key, then bump rightwards to System.
    set_frame(&mut app, |f| f.inventory = true);
    app.update();
    assert_eq!(active_tab(&app), MenuPage::Items);
    // Bump until System (index 3 in ALL).
    let sys_idx = MenuPage::ALL
        .iter()
        .position(|p| *p == MenuPage::System)
        .unwrap();
    for _ in 0..sys_idx {
        set_frame(&mut app, |f| f.page_right = true);
        app.update();
    }
    assert_eq!(active_tab(&app), MenuPage::System);
}

/// `allow_page_turn=false`.
#[test]
fn system_tab_left_right_never_turns_the_page() {
    let mut app = grid_app();
    // Open + reach the System tab.
    set_frame(&mut app, |f| f.inventory = true);
    app.update();
    let sys_idx = MenuPage::ALL
        .iter()
        .position(|p| *p == MenuPage::System)
        .unwrap();
    for _ in 0..sys_idx {
        set_frame(&mut app, |f| f.page_right = true);
        app.update();
    }
    assert_eq!(active_tab(&app), MenuPage::System);
    let page_before = crate::menu::test_support::active_pages(app.world()).active;

    // Hammer LEFT then RIGHT many times — enough to reach an edge under the old
    // (leaky) behaviour and then "turn the page" on the following press.
    for i in 0..8 {
        let go_left = i % 2 == 0;
        set_frame(&mut app, |f| {
            if go_left {
                f.left = true;
            } else {
                f.right = true;
            }
        });
        app.update();
        let focus =
            crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus();
        assert!(
            !matches!(focus, MenuFocus::EdgeLeft | MenuFocus::EdgeRight),
            "step {i}: Grid System nav must not land on a page-turn edge, got {focus:?}",
        );
        assert_eq!(
            active_tab(&app),
            MenuPage::System,
            "step {i}: the Grid tab must stay on System",
        );
        assert_eq!(
            crate::menu::test_support::active_pages(app.world()).active,
            page_before,
            "step {i}: the shared page must not turn under Grid LEFT/RIGHT",
        );
    }
}

/// Selecting an item control equips it (via the shared dispatcher → equip path).
#[test]
fn selecting_an_item_dispatches_equip() {
    let mut app = grid_app();
    // Own an equippable item (the Axe has a held_item_id).
    let gun_sword = ambition_platformer2d::items::test_item("gunsword");
    assert!(
        ambition_platformer2d::items::test_item_catalog()
            .held_item_id(gun_sword)
            .is_some()
    );
    app.world_mut().resource_mut::<OwnedItems>().grant(
        ambition_platformer2d::items::test_item_catalog(),
        gun_sword,
        1,
    );
    // Open + focus item 1.
    set_frame(&mut app, |f| f.inventory = true);
    app.update();
    assert_eq!(active_tab(&app), MenuPage::Items);
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut())
        .mark_keyboard(MenuFocus::Item(crate::menu::model::flat_cell("gunsword")));
    set_frame(&mut app, |f| f.select = true);
    app.update();
    assert_eq!(
        equipped_in_hand(&mut app),
        Some(gun_sword),
        "selecting the item equipped it through dispatch_menu_action"
    );
}

/// A controller submit and a tap are ONE event, not two code paths.
///
/// What it cannot see is WHICH spelling ran. This asserts the event itself: a keyboard select
/// publishes the same `MenuActionActivated` the renderer's pointer bridge publishes, so the
/// re-pin, the republish invalidation and the close handling exist once instead of twice.
#[test]
fn a_keyboard_select_publishes_the_same_activation_a_tap_does() {
    use ambition_platformer2d::menu::MenuActionActivated;

    let mut app = grid_app();
    let gun_sword = ambition_platformer2d::items::test_item("gunsword");
    app.world_mut().resource_mut::<OwnedItems>().grant(
        ambition_platformer2d::items::test_item_catalog(),
        gun_sword,
        1,
    );
    set_frame(&mut app, |f| f.inventory = true);
    app.update();
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut())
        .mark_keyboard(MenuFocus::Item(crate::menu::model::flat_cell("gunsword")));
    set_frame(&mut app, |f| f.select = true);
    app.update();

    let published: Vec<MenuPageAction> = app
        .world_mut()
        .resource_mut::<bevy::ecs::message::Messages<MenuActionActivated<MenuPageAction>>>()
        .drain()
        .map(|activation| activation.action)
        .collect();
    assert_eq!(
        published,
        vec![MenuPageAction::Equip(crate::menu::model::flat_cell("gunsword"), gun_sword)],
        "the keyboard route announced the choice instead of acting on it privately"
    );
}

/// On the System tab, selecting a settings row applies it through the shared IR
/// (`apply_settings_option`): drilling into Audio then toggling a row mutates
/// `UserSettings`. We assert the System select path reaches the dispatcher by
/// drilling into an entry (open_entry becomes Some).
#[test]
fn system_select_drills_and_dispatches() {
    let mut app = grid_app();
    // Esc opens directly on the System tab (the entry→tab mapping).
    set_frame(&mut app, |f| f.start = true);
    app.update();
    assert_eq!(active_tab(&app), MenuPage::System, "Esc opens on System");
    // (no bumping needed — Esc already lands on System)
    let sys_idx = 0usize;
    for _ in 0..sys_idx {
        set_frame(&mut app, |f| f.page_right = true);
        app.update();
    }
    assert_eq!(active_tab(&app), MenuPage::System);
    // Find a drillable entry row (Audio) and land the cursor on it.
    let settings = app.world().resource::<UserSettings>().clone();
    let model = SystemMenuModel::build(&settings, &Default::default(), &Default::default());
    let rows = system_rows(&model, None);
    let audio_row = rows
        .iter()
        .position(|r| matches!(r, SystemRow::Entry(SystemMenuEntryId::Audio)));
    if let Some(idx) = audio_row {
        crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut())
            .mark_keyboard(MenuFocus::System(idx));
        set_frame(&mut app, |f| f.select = true);
        app.update();
        assert_eq!(
            crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(app.world())
                .open_entry,
            Some(SystemMenuEntryId::Audio),
            "selecting the Audio entry drilled into it (System dispatch path)"
        );
    }
}

/// Selecting Quit-to-Desktop on the System tab writes `AppExit`.
#[test]
fn system_quit_dispatches_app_exit() {
    let mut app = grid_app();
    // Esc opens directly on System (the entry→tab mapping).
    set_frame(&mut app, |f| f.start = true);
    app.update();
    assert_eq!(active_tab(&app), MenuPage::System);
    let settings = app.world().resource::<UserSettings>().clone();
    let model = SystemMenuModel::build(&settings, &Default::default(), &Default::default());
    let rows = system_rows(&model, None);
    let quit_idx = rows
        .iter()
        .position(|r| matches!(r, SystemRow::Entry(SystemMenuEntryId::Quit)))
        .expect("Quit entry present in the System IR");
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut())
        .mark_keyboard(MenuFocus::System(quit_idx));
    set_frame(&mut app, |f| f.select = true);
    app.update();
    let exits = app
        .world_mut()
        .resource_mut::<bevy::ecs::message::Messages<bevy::app::AppExit>>()
        .drain()
        .count();
    assert!(exits >= 1, "Quit dispatched an AppExit");
}

/// Back closes the menu and preserves a pause that preceded it.
#[test]
fn back_closes_and_preserves_an_existing_pause() {
    // Opened from gameplay → Back restores Playing.
    let mut app = grid_app();
    set_frame(&mut app, |f| f.inventory = true);
    app.update();
    // Let the open's `NextState(Paused)` transition settle (it applies on the
    // next StateTransition, exactly as frames pass in the real app). Clear the
    // frame first so the still-set inventory bit doesn't re-toggle the menu (the
    // real app rebuilds the frame each tick via the input populators).
    set_frame(&mut app, |_| {});
    app.update();
    assert!(is_open(&app));
    assert!(matches!(
        app.world().resource::<State<GameMode>>().get(),
        GameMode::Paused
    ));
    set_frame(&mut app, |f| f.back = true);
    app.update();
    assert!(!is_open(&app), "Back closed the menu");
    set_frame(&mut app, |_| {});
    app.update();
    assert!(
        matches!(
            app.world().resource::<State<GameMode>>().get(),
            GameMode::Playing
        ),
        "opened from gameplay → close returns to Playing"
    );

    // Opened while already Paused → Back closes but stays Paused.
    let mut app = grid_app();
    app.world_mut()
        .resource_mut::<NextState<GameMode>>()
        .set(GameMode::Paused);
    app.update();
    set_frame(&mut app, |f| f.inventory = true);
    app.update();
    set_frame(&mut app, |_| {});
    app.update();
    assert!(is_open(&app));
    set_frame(&mut app, |f| f.back = true);
    app.update();
    set_frame(&mut app, |_| {});
    app.update();
    assert!(!is_open(&app));
    assert!(
        matches!(
            app.world().resource::<State<GameMode>>().get(),
            GameMode::Paused
        ),
        "a pause that preceded the menu stays in effect"
    );
}

// ⛔⛤ **`cross_backend_model_parity_inventory_and_system` WAS DELETED ON
// 2026-09-12 RATHER THAN REWRITTEN, and `D-PARITY-SELF` in `queue.md` is the
// receipt.** It built BOTH sides from ONE closure — `let cube_pages = build();
// let grid_pages = build();`, no backend argument anywhere — so it asserted that
// one function is deterministic and reported it as cross-backend parity. The
// thing it claimed to check was the thing it did to construct its subject.
//
// ⇒ Measured before deleting: both backends DO share the builder, so on model
// CONTENT the arm really was a tautology — but one of the builder's nine
// arguments, `window_start`, was gated on a DIFFERENT FIELD per backend, and that
// axis was the one it could never see. With one owner the axis is gone. **A
// guard that cannot fail is worse than no guard, because somebody trusts it.**

/// NAV ↔ RENDER agreement: the cursor focus key we compute (and hand the
/// renderer as `view.focused`) equals the `focus` the renderer tags on the
/// matching control. We build the Items page, take the control for the focused
/// item, and confirm `cursor_focus_key` resolves to that control's rect-derived
/// key — so the highlighted control is exactly the one nav points at.
#[test]
fn cursor_focus_key_matches_a_rendered_control() {
    let mut owned = OwnedItems::default();
    let gun_sword = ambition_platformer2d::items::test_item("gunsword");
    owned.grant(ambition_platformer2d::items::test_item_catalog(), gun_sword, 1);
    let settings = UserSettings::default();
    let pages = build_inventory_pages(
        &ambition_platformer2d::items::Inventory::new(&owned, None),
        ambition_platformer2d::items::test_item_catalog(), &crate::menu::model::flat_cells(),
        &ambition_platformer2d::items::EquippedItems::default(),
        MenuFocus::Item(crate::menu::model::flat_cell("gunsword")),
        &settings,
        &Default::default(),
        &Default::default(),
        0,
        None,
     crate::menu::model::InventoryLayout::default().for_cells(&crate::menu::model::flat_cells()));
    let items = pages.iter().find(|p| p.id == MenuPage::Items).unwrap();
    let model = SystemMenuModel::build(&settings, &Default::default(), &Default::default());
    let key = cursor_focus_key(
        items,
        MenuPage::Items,
        MenuFocus::Item(crate::menu::model::flat_cell("gunsword")),
        &model,
        None,
        None,
    )
    .expect("focused item resolves to a rendered control");
    // The key must equal the rect-derived key of SOME actionable control whose
    // action maps back to the gun-sword slot — i.e. it addresses a real tagged control.
    let rows = system_rows_with_quality_prompt(&model, None, None);
    let matching = items.nodes.iter().any(|n| {
        matches!(n, MenuNode::Control { rect, kind, action: Some(a), .. }
            if focus_for_action(*a, MenuPage::Items, &rows) == MenuFocus::Item(crate::menu::model::flat_cell("gunsword"))
                && MenuFocusKey::of(*kind, *rect) == key)
    });
    assert!(
        matching,
        "the focus key addresses a tagged control the renderer drew"
    );
}

/// ⛔ THE QUALITY-CONFIRM PROMPT INSERTS TWO ROWS MID-LIST, AND NOTHING BUILT
/// THEM. Every caller of `system_rows_with_quality_prompt` in every test passes
/// `None`, and no test ever puts a `Some` into `VisualQualityConfirmState` --
/// so `SystemRow::QualityApply` / `QualityCancel` were constructible by the
/// program and by nothing that checks it.
///
/// It matters because of WHERE they land: immediately after the `VisualQuality`
/// option, in the MIDDLE of the Video screen, so every row below shifts by two.
/// Row indices are the menu's addressing -- scroll windows, the hover cache's
/// `cache.rows`, pointer hit-testing and `focus_for_action` all key off them,
/// and all of them were exercised only against the shorter list.
#[test]
fn a_pending_quality_choice_inserts_two_rows_after_the_quality_option() {
    let settings = UserSettings::default();
    let model = SystemMenuModel::build(&settings, &Default::default(), &Default::default());
    let open = Some(SystemMenuEntryId::Video);

    let without = system_rows_with_quality_prompt(&model, open, None);
    let with = system_rows_with_quality_prompt(&model, open, Some(VisualQualityProfile::Potato));

    assert_eq!(
        with.len(),
        without.len() + 2,
        "a pending choice adds exactly the Apply and Cancel rows"
    );

    // The quality option's own position is unchanged, and the two new rows sit
    // directly after it -- not appended at the end, which is what makes every
    // row below shift.
    let at = |rows: &[SystemRow]| {
        rows.iter()
            .position(|r| matches!(r, SystemRow::Setting(SettingsOptionId::VisualQuality)))
            .expect("the Video screen offers the VisualQuality setting")
    };
    let quality_at = at(&without);
    assert_eq!(at(&with), quality_at, "the option itself does not move");
    assert!(
        matches!(with[quality_at + 1], SystemRow::QualityApply(VisualQualityProfile::Potato)),
        "Apply follows the option and carries the PENDING profile, not the live one"
    );
    assert!(
        matches!(with[quality_at + 2], SystemRow::QualityCancel),
        "Cancel follows Apply"
    );

    // Everything below the option is the same list, shifted by two. This is the
    // half a length check alone would miss: rows appended at the end would also
    // be +2 and would break no index.
    assert_eq!(
        &with[quality_at + 3..],
        &without[quality_at + 1..],
        "the rows below the prompt are unchanged in content and order"
    );
    assert_eq!(
        &with[..=quality_at],
        &without[..=quality_at],
        "the rows above the prompt are untouched"
    );
}

fn focus_zone(app: &App) -> GridFocusZone {
    crate::menu::test_support::menu_component::<GridMenuTabState>(app.world()).focus_zone
}

/// Fix 4: UP from the top body row moves focus onto the TAB BAR; LEFT/RIGHT then
/// cycle tabs (live); SELECT activates the focused tab and drops back into the body.
#[test]
fn arrow_keys_navigate_to_and_activate_tabs() {
    let mut app = grid_app();
    set_frame(&mut app, |f| f.inventory = true);
    app.update();
    set_frame(&mut app, |_| {});
    app.update();
    assert_eq!(active_tab(&app), MenuPage::Items);
    assert_eq!(focus_zone(&app), GridFocusZone::Body, "starts in the body");

    // Cursor is on Item(0) (top row); UP reaches the tab bar.
    set_frame(&mut app, |f| f.up = true);
    app.update();
    assert_eq!(
        focus_zone(&app),
        GridFocusZone::Tabs,
        "UP from top row → tabs"
    );

    // RIGHT cycles to the next tab (Items → Map in MenuPage::ALL).
    set_frame(&mut app, |f| f.right = true);
    app.update();
    assert_eq!(active_tab(&app), MenuPage::ALL[1], "RIGHT cycles tabs");
    assert_eq!(
        focus_zone(&app),
        GridFocusZone::Tabs,
        "still on the tab bar"
    );

    // SELECT activates the focused tab and drops focus back into the body.
    set_frame(&mut app, |f| f.select = true);
    app.update();
    assert_eq!(
        focus_zone(&app),
        GridFocusZone::Body,
        "SELECT activates the tab + returns to the body"
    );
    assert_eq!(
        active_tab(&app),
        MenuPage::ALL[1],
        "stays on the chosen tab"
    );
}

/// Fix 4: DOWN from the tab bar also activates the focused tab and returns to body.
#[test]
fn down_from_tab_bar_returns_to_body() {
    let mut app = grid_app();
    set_frame(&mut app, |f| f.inventory = true);
    app.update();
    set_frame(&mut app, |_| {});
    app.update();
    set_frame(&mut app, |f| f.up = true);
    app.update();
    assert_eq!(focus_zone(&app), GridFocusZone::Tabs);
    set_frame(&mut app, |f| f.down = true);
    app.update();
    assert_eq!(focus_zone(&app), GridFocusZone::Body, "DOWN drops to body");
}

/// Fix 4: UP from a NON-top body cell navigates within the body (does NOT escape
/// to the tab bar), so the tab affordance only triggers from the top row.
#[test]
fn up_from_non_top_row_stays_in_body() {
    let mut app = grid_app();
    set_frame(&mut app, |f| f.inventory = true);
    app.update();
    set_frame(&mut app, |_| {});
    app.update();
    // Park the cursor on the second row.
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut())
        .mark_keyboard(MenuFocus::Item(DEFAULT_COLUMNS));
    set_frame(&mut app, |f| f.up = true);
    app.update();
    assert_eq!(
        focus_zone(&app),
        GridFocusZone::Body,
        "UP from row 2 stays in the body"
    );
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus(),
        MenuFocus::Item(0),
        "UP moved the cursor up one row instead of escaping to tabs"
    );
}

use crate::menu::test_support::trigger_over;
use ambition_platformer2d::menu::render::bevy_ui::BevyUiMenuTab;
use ambition_platformer2d::menu::AmbitionMenuControl;

/// A tap follows the picking press and release paths.
fn press_interaction(app: &mut App, entity: Entity) {
    crate::menu::test_support::trigger_press(app, entity);
    app.update();
    crate::menu::test_support::trigger_release(app, entity);
    app.update();
}

/// A render-capable harness: the open/nav systems PLUS `grid_menu_republish_view`
/// and the pointer observers, so a test can drive the actual spawned `bevy_ui`
/// control/tab entities (the body the user sees).
fn render_app() -> App {
    let mut app = grid_app();
    install_bevy_ui_menu_actions::<MenuPageAction>(&mut app);
    install_bevy_ui_menu_tabs(&mut app);
    // ONE registration each. The action consumer is already registered by
    // `grid_app`, so it gets the pointer path's ordering PINS here rather than a
    // second copy of the system — the bridge publishes in
    // `BevyUiMenuInteractionSet`, so it has to run first or a click is dispatched
    // a frame late.
    app.configure_sets(
        Update,
        BevyUiMenuInteractionSet.before(menu_action_activated),
    );
    app.add_systems(
        Update,
        (crate::menu::system_cache::cache_system_menu, grid_menu_republish_view).chain().after(menu_action_activated),
    );
    app.add_systems(
        Update,
        grid_menu_tab_activated
            .after(BevyUiMenuInteractionSet)
            .before(grid_menu_republish_view),
    );
    app
}

/// Collect the actions of the spawned `AmbitionMenuControl` entities (the body
/// the flat renderer actually drew this frame).
fn rendered_actions(app: &mut App) -> Vec<MenuPageAction> {
    let mut q = app
        .world_mut()
        .query::<&AmbitionMenuControl<MenuPageAction>>();
    q.iter(app.world())
        .filter_map(|c| c.action)
        .collect::<Vec<_>>()
}

fn switch_to_tab(app: &mut App, page: MenuPage) {
    // Clear any held input bits so the open/nav systems don't re-toggle / re-nav
    // the menu while we settle the tab (the real app rebuilds the frame each tick).
    set_frame(app, |_| {});
    crate::menu::test_support::active_pages_mut(app.world_mut())
        .active = Some(page);
    // republish builds the tree via `commands.queue`, so it materializes one
    // update later; two updates guarantees the spawn applied.
    app.update();
    app.update();
}

/// Fix 3: a keyboard select that dispatches an action FORCES the next republish
/// (clears `last_key`) so the view reflects the new state immediately, without
/// waiting for a cursor move. After equipping via SELECT, `last_key` is cleared.
#[test]
fn select_forces_republish_so_view_refreshes_immediately() {
    let mut app = render_app();
    let gun_sword = ambition_platformer2d::items::test_item("gunsword");
    app.world_mut().resource_mut::<OwnedItems>().grant(
        ambition_platformer2d::items::test_item_catalog(),
        gun_sword,
        1,
    );
    set_frame(&mut app, |f| f.inventory = true);
    app.update();
    set_frame(&mut app, |_| {});
    app.update();
    // Let republish settle so `last_key` is Some(..) before the select.
    app.update();
    assert!(
        crate::menu::test_support::menu_component::<GridMenuTabState>(app.world())
            .last_key
            .is_some(),
        "republish recorded a key before the select"
    );
    // Focus the Axe and SELECT it (equips via dispatch_menu_action). The nav
    // system clears `last_key` so the republish is forced even though the cursor
    // did not move.
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut())
        .mark_keyboard(MenuFocus::Item(crate::menu::model::flat_cell("gunsword")));
    set_frame(&mut app, |f| f.select = true);
    app.update();
    assert_eq!(
        equipped_in_hand(&mut app),
        Some(gun_sword),
        "select equipped the item"
    );
    // Directly exercise the dirty check: after a dispatch the nav system set
    // `last_key = None`, so the NEXT `grid_menu_republish_view` MUST rebuild (it
    // cannot early-return on an equal key). Clear the frame + run an update; the
    // rebuild then re-records a key (proving it ran rather than skipping).
    set_frame(&mut app, |_| {});
    app.update();
    assert!(
        crate::menu::test_support::menu_component::<GridMenuTabState>(app.world())
            .last_key
            .is_some(),
        "the forced republish rebuilt the view and re-recorded a key"
    );
}

/// BUG 1: switching the grid tab to System makes the RENDERED model BE the
/// System page — the spawned controls carry System actions, NOT Items' Equip/Use.
#[test]
fn switching_tab_renders_that_pages_model() {
    let mut app = render_app();
    // Own an item so Items has an Equip action to distinguish from System.
    let gun_sword = ambition_platformer2d::items::test_item("gunsword");
    app.world_mut().resource_mut::<OwnedItems>().grant(ambition_platformer2d::items::test_item_catalog(), gun_sword, 1);
    set_frame(&mut app, |f| f.inventory = true);
    app.update();
    set_frame(&mut app, |_| {}); // release the key so it doesn't re-toggle
    app.update();
    // On Items, an Equip action is present; no System action.
    let items_actions = rendered_actions(&mut app);
    assert!(
        items_actions
            .iter()
            .any(|a| matches!(a, MenuPageAction::Equip(..))),
        "Items tab renders an Equip control"
    );

    // Switch to System: the body must now carry System drill/option actions and
    // NO Items Equip/Use.
    switch_to_tab(&mut app, MenuPage::System);
    let system_actions = rendered_actions(&mut app);
    assert!(
        system_actions.iter().any(|a| matches!(
            a,
            MenuPageAction::OpenSystemEntry(_)
                | MenuPageAction::System(_)
                | MenuPageAction::SystemOption(_)
                | MenuPageAction::SystemAction(_)
        )),
        "System tab renders System controls, got {system_actions:?}"
    );
    assert!(
        !system_actions
            .iter()
            .any(|a| matches!(a, MenuPageAction::Equip(..) | MenuPageAction::Use(..))),
        "System tab body is NOT the Items page"
    );
}

/// BUG 2: the flat renderer NEVER draws the cube's page-turn EDGE controls
/// (`MenuPageAction::ChangePage`) — the tab bar replaces them.
#[test]
fn flat_renderer_skips_page_turn_edge_controls() {
    let mut app = render_app();
    set_frame(&mut app, |f| f.inventory = true);
    app.update();
    set_frame(&mut app, |_| {});
    app.update();
    for page in MenuPage::ALL {
        switch_to_tab(&mut app, page);
        let actions = rendered_actions(&mut app);
        assert!(
            !actions
                .iter()
                .any(|a| matches!(a, MenuPageAction::ChangePage(_))),
            "{page:?} tab: no ChangePage edge controls drawn, got {actions:?}"
        );
    }
}

/// A picking tap selects its tab or activates its item row.
#[test]
fn interaction_press_switches_tab_and_dispatches_item() {
    let mut app = render_app();
    let gun_sword = ambition_platformer2d::items::test_item("gunsword");
    app.world_mut().resource_mut::<OwnedItems>().grant(ambition_platformer2d::items::test_item_catalog(), gun_sword, 1);
    set_frame(&mut app, |f| f.inventory = true);
    app.update();
    set_frame(&mut app, |_| {});
    app.update();
    assert_eq!(active_tab(&app), MenuPage::Items);

    // Find the System tab entity and click it.
    let sys_tab = {
        let mut q = app.world_mut().query::<(Entity, &BevyUiMenuTab)>();
        q.iter(app.world())
            .find(|(_, t)| t.index == tab_index_of(MenuPage::System))
            .map(|(e, _)| e)
            .expect("System tab entity spawned")
    };
    press_interaction(&mut app, sys_tab);
    app.update();
    assert_eq!(
        active_tab(&app),
        MenuPage::System,
        "clicking the System tab switched tabs"
    );

    // Back to Items, then click the Axe item control → it equips.
    switch_to_tab(&mut app, MenuPage::Items);
    let axe_ctrl = {
        let mut q = app
            .world_mut()
            .query::<(Entity, &AmbitionMenuControl<MenuPageAction>)>();
        q.iter(app.world())
            .find(|(_, c)| matches!(c.action, Some(MenuPageAction::Equip(_, i)) if i == gun_sword))
            .map(|(e, _)| e)
            .expect("Axe equip control spawned")
    };
    press_interaction(&mut app, axe_ctrl);
    app.update();
    assert_eq!(
        equipped_in_hand(&mut app),
        Some(gun_sword),
        "clicking the item equipped it through dispatch_menu_action"
    );
}

/// Drive the routing with two SEPARATE Esc rising edges and assert open then closed.
#[test]
fn esc_open_then_close_is_one_toggle() {
    let mut app = grid_app();
    // First Esc: open.
    set_frame(&mut app, |f| f.start = true);
    app.update();
    assert!(is_open(&app), "first Esc opens");
    // Release Esc (so the next press is a fresh rising edge).
    set_frame(&mut app, |_| {});
    app.update();
    assert!(is_open(&app), "menu stays open while Esc is released");
    // Second Esc: close (and NOT reopen on the same press across frames).
    set_frame(&mut app, |f| f.start = true);
    app.update();
    app.update(); // a held multi-frame Start must not re-open.
    assert!(!is_open(&app), "second Esc closes and does NOT reopen");
}

/// BUG 6 (routing): the entry key sets the active tab per the mapping —
/// inventory→Items, Esc→System, map→Map.
#[test]
fn open_routing_lands_on_mapped_tab() {
    // Inventory key → Items.
    let mut app = grid_app();
    set_frame(&mut app, |f| f.inventory = true);
    app.update();
    assert_eq!(active_tab(&app), MenuPage::Items);

    // Esc → System.
    let mut app = grid_app();
    set_frame(&mut app, |f| f.start = true);
    app.update();
    assert_eq!(active_tab(&app), MenuPage::System);

    // Map key → Map.
    let mut app = grid_app();
    set_frame(&mut app, |f| f.map = true);
    app.update();
    assert_eq!(active_tab(&app), MenuPage::Map);
}

/// ⭐ Q70, THE SHIPPED INSTALL: the Grid backend observes no pointer hover, so
/// no hover can write its cursor. The arm below composes its systems by hand
/// and cannot see an observer the install adds; this one asks the install.
/// The control is the install's press observers, which are counted.
#[test]
fn the_grid_install_observes_no_pointer_hover() {
    use bevy::picking::events::{Over, Pointer, Press};

    let mut app = App::new();
    install_grid_unified_menu(&mut app);
    let world = app.world_mut();
    let over = world.register_event_key::<Pointer<Over>>();
    let press = world.register_event_key::<Pointer<Press>>();
    let watching = |world: &mut World, key| {
        world
            .query::<&bevy::ecs::observer::Observer>()
            .iter(world)
            .filter(|observer| observer.descriptor().event_keys().contains(&key))
            .count()
    };
    assert!(watching(world, press) > 0, "control: the install observes presses, so the census sees its observers");
    assert_eq!(watching(world, over), 0, "the Grid install observes a pointer hover; a hover must not move the cursor (Q70)");
}

/// ⭐ Q70: A HOVER IS A THIRD STATE, NOT A CURSOR MOVE.
///
/// A genuine mouse hovers a row other than the one the cursor is on: the
/// cursor stays where it was (the renderer draws the hover itself, from
/// `PickingInteraction`). A tap on the row still equips its item.
#[test]
fn a_hover_over_a_grid_row_leaves_the_cursor_and_a_press_still_activates_it() {
    use ambition_platformer2d::input::{ActiveDevice, SeatActiveDevices};

    let mut app = render_app();
    let gun_sword = ambition_platformer2d::items::test_item("gunsword");
    app.world_mut().resource_mut::<OwnedItems>().grant(
        ambition_platformer2d::items::test_item_catalog(),
        gun_sword,
        1,
    );
    set_frame(&mut app, |f| f.inventory = true);
    app.update();
    set_frame(&mut app, |_| {});
    app.update();
    app.update();
    let parked = MenuFocus::Item(0);
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut())
        .mark_keyboard(parked);
    app.world_mut()
        .resource_mut::<SeatActiveDevices>()
        .mark_primary(ActiveDevice::Mouse);
    let axe_ctrl = {
        let mut q = app
            .world_mut()
            .query::<(Entity, &AmbitionMenuControl<MenuPageAction>)>();
        q.iter(app.world())
            .find(|(_, c)| matches!(c.action, Some(MenuPageAction::Equip(_, i)) if i == gun_sword))
            .map(|(e, _)| e)
            .expect("Axe equip control spawned")
    };
    assert_ne!(
        parked,
        MenuFocus::Item(crate::menu::model::flat_cell("gunsword")),
        "premise: the hover is over another row"
    );

    trigger_over(&mut app, axe_ctrl);
    app.world_mut()
        .entity_mut(axe_ctrl)
        .insert(bevy::picking::hover::PickingInteraction::Hovered);
    app.update();
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus(),
        parked,
        "a hover moved the Grid cursor"
    );

    press_interaction(&mut app, axe_ctrl);
    app.update();
    assert_eq!(
        equipped_in_hand(&mut app),
        Some(gun_sword),
        "control: a press on the row still activates it"
    );
}

// ---- Features C/D: Grid independent scroll (mouse wheel + scrollbar drag) ----

/// A Grid harness opened on the System tab, drilled into the long Developer list,
/// with the wheel + drag scroll appliers wired exactly as `install_grid_unified_menu`
/// orders them (before republish). Mirrors the cube's `scroll_app`.
fn scroll_grid_app() -> App {
    let mut app = grid_app();
    app.add_message::<bevy::input::mouse::MouseWheel>();
    crate::menu::test_support::add_scroll_window(&mut app);
    app.add_message::<ambition_platformer2d::menu::MenuScrollDragged>();
    app.add_systems(
        Update,
        (grid_menu_scroll_wheel, grid_menu_apply_scroll_drag).before(grid_menu_nav),
    );
    // Open on the System tab, drilled into Developer (the long, scrollable list).
    crate::menu::test_support::inventory_state_mut(app.world_mut()).visible = true;
    {
        crate::menu::test_support::active_pages_mut(app.world_mut()).active =
            Some(MenuPage::System);
        crate::menu::test_support::menu_component_mut::<GridMenuTabState>(app.world_mut())
            .system_window_start = None;
    }
    crate::menu::test_support::menu_component_mut::<KaleidoscopeSystemNav>(app.world_mut())
        .open_entry = Some(SystemMenuEntryId::Developer);
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut())
        .mark_keyboard(MenuFocus::System(0));
    app.update();
    app
}

/// The live Developer-drill row count (built the SAME way the scroll appliers do,
/// via `SystemMenuParams::model`), so the test clamps against the real range.
fn grid_scroll_total_rows(app: &mut App) -> usize {
    use bevy::ecs::system::RunSystemOnce;
    app.world_mut()
        .run_system_once(
            |settings: Res<UserSettings>,
             system_nav: Single<(Entity, &KaleidoscopeSystemNav)>,
             system: SystemMenuParams| {
                let (menu, system_nav) = system_nav.into_inner();
                let model = system.model(&settings, menu, None);
                grid_system_row_count(MenuPage::System, system_nav, &model, None)
            },
        )
        .unwrap()
}

fn grid_window_start(app: &App) -> Option<usize> {
    crate::menu::test_support::menu_component::<GridMenuTabState>(app.world()).system_window_start
}

/// Feature D: a `MouseWheel` down over the System tab advances the scroll override
/// (window_start) but NOT the selection cursor; clamped at the ends.
#[test]
fn grid_mouse_wheel_scrolls_window_not_selection() {
    let mut app = scroll_grid_app();
    let total = grid_scroll_total_rows(&mut app);
    assert!(
        total > SYSTEM_VISIBLE_ROWS,
        "fixture must overflow: {total}"
    );
    let max = system_max_window_start(total, SYSTEM_VISIBLE_ROWS);

    let cursor_before =
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus();
    assert_eq!(grid_window_start(&app), None, "starts following the cursor");

    // Three wheel-down notches → window_start == 3, cursor unchanged.
    for _ in 0..3 {
        crate::menu::test_support::wheel(&mut app, -1.0);
        app.update();
    }
    assert_eq!(
        grid_window_start(&app),
        Some(3),
        "three wheel-down notches scroll the window to row 3"
    );
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus(),
        cursor_before,
        "the wheel must NOT move the selection cursor (Feature D)"
    );

    // Many more notches clamp at the bottom (system_max_window_start).
    for _ in 0..100 {
        crate::menu::test_support::wheel(&mut app, -1.0);
        app.update();
    }
    assert_eq!(
        grid_window_start(&app),
        Some(max),
        "the wheel clamps at the bottom of the range"
    );
}

/// Feature C/D: with a scroll override active, a HOVER/cursor-follow does NOT change
/// the window (the override wins → hovering no longer scrolls); a keyboard move
/// CLEARS the override so the window resumes following the cursor.
#[test]
fn grid_override_survives_hover_and_clears_on_keyboard() {
    let mut app = scroll_grid_app();

    // Establish an override via a wheel notch.
    crate::menu::test_support::wheel(&mut app, -1.0);
    app.update();
    assert_eq!(grid_window_start(&app), Some(1), "wheel set an override");

    // A cursor move (here a keyboard mark) with the override set leaves the
    // EFFECTIVE window at the override: the list does not scroll.
    app.world_mut()
        .resource_mut::<ambition_platformer2d::input::SeatActiveDevices>()
        .mark_primary(ambition_platformer2d::input::ActiveDevice::Mouse);
    crate::menu::test_support::menu_component_mut::<KaleidoscopeCursor>(app.world_mut())
        .mark_keyboard(MenuFocus::System(0));
    app.update();
    assert_eq!(
        grid_window_start(&app),
        Some(1),
        "the override survives a hover — hovering does not scroll"
    );

    // A DOWN keypress moves the cursor and CLEARS the override.
    set_frame(&mut app, |f| f.down = true);
    app.update();
    assert_eq!(
        grid_window_start(&app),
        None,
        "keyboard nav resumes cursor-follow scrolling (Features C/D)"
    );
}

/// Feature C: applying the engine's neutral `MenuScrollDragged` fraction (the
/// scrollbar-drag signal) sets the Grid override proportionally across the range —
/// the Grid equivalent of the cube's drag test.
#[test]
fn grid_scrollbar_drag_fraction_sets_window_start_proportionally() {
    let mut app = scroll_grid_app();
    let total = grid_scroll_total_rows(&mut app);
    let max = system_max_window_start(total, SYSTEM_VISIBLE_ROWS);
    assert!(max > 0, "fixture must be scrollable");

    let cursor_before =
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus();

    // Drag to the BOTTOM of the track (fraction 1.0) → window_start == max.
    crate::menu::test_support::scroll_drag(&mut app, 1.0);
    app.update();
    assert_eq!(
        grid_window_start(&app),
        Some(max),
        "fraction 1.0 scrolls to the bottom (Feature C)"
    );

    // Drag to the MIDDLE (fraction 0.5) → ~half the range.
    crate::menu::test_support::scroll_drag(&mut app, 0.5);
    app.update();
    assert_eq!(
        grid_window_start(&app),
        Some((0.5 * max as f32).round() as usize),
        "fraction 0.5 maps to the middle of the range"
    );
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus(),
        cursor_before,
        "a scrollbar drag does not move the selection cursor"
    );
}

/// `Q75`: Start during a conversation opens the menu on the System tab and
/// pauses the world; closing returns to the conversation, not to gameplay.
#[test]
fn start_during_a_conversation_opens_the_menu_and_closes_back_to_it() {
    let mut app = grid_app();
    app.world_mut()
        .resource_mut::<NextState<GameMode>>()
        .set(GameMode::Dialogue);
    app.update();
    set_frame(&mut app, |f| f.start = true);
    app.update();
    set_frame(&mut app, |_| {});
    app.update();
    assert!(is_open(&app), "Start opens the menu over the conversation");
    assert_eq!(active_tab(&app), MenuPage::System);
    assert_eq!(
        *app.world().resource::<State<GameMode>>().get(),
        GameMode::Paused,
        "the menu pauses the world, which a conversation need not stop"
    );
    set_frame(&mut app, |f| f.start = true);
    app.update();
    set_frame(&mut app, |_| {});
    app.update();
    assert!(!is_open(&app), "Start closes the menu");
    assert_eq!(
        *app.world().resource::<State<GameMode>>().get(),
        GameMode::Dialogue,
        "closing returns to the conversation"
    );
}

/// `Q75`: the map and the inventory are faces of one menu. A face key turns the
/// open menu to its own tab; pressed on its own tab, it closes the menu.
#[test]
fn a_face_key_turns_the_open_menu_to_its_tab_and_closes_it_from_there() {
    let mut app = grid_app();
    let press = |app: &mut App, f: fn(&mut MenuControlFrame)| {
        set_frame(app, f);
        app.update();
        set_frame(app, |_| {});
        app.update();
    };
    press(&mut app, |f| f.inventory = true);
    assert!(is_open(&app));
    assert_eq!(active_tab(&app), MenuPage::Items);
    press(&mut app, |f| f.map = true);
    assert!(is_open(&app), "the map key over the inventory turns, it does not close");
    assert_eq!(active_tab(&app), MenuPage::Map);
    press(&mut app, |f| f.inventory = true);
    assert!(is_open(&app), "the inventory key over the map turns, it does not close");
    assert_eq!(active_tab(&app), MenuPage::Items);
    press(&mut app, |f| f.inventory = true);
    assert!(!is_open(&app), "the inventory key on its own tab closes the menu");
    press(&mut app, |f| f.map = true);
    assert_eq!(active_tab(&app), MenuPage::Map);
    press(&mut app, |f| f.map = true);
    assert!(!is_open(&app), "the map key on its own tab closes the menu");
}

#[test]
fn a_platform_pause_opens_the_grid_and_keeps_it_open() {
    let mut app = grid_app();
    app.world_mut().write_message(ambition_platformer2d::game_shell::PauseRequested);
    app.update();
    app.update();
    assert!(is_open(&app));
    assert_eq!(active_tab(&app), MenuPage::System);
    assert_eq!(*app.world().resource::<State<GameMode>>().get(), GameMode::Paused);
    app.world_mut().write_message(ambition_platformer2d::game_shell::PauseRequested);
    app.update();
    assert!(is_open(&app), "a platform pause request must not close the menu");
}

#[test]
fn foreign_menu_messages_cannot_drill_turn_or_scroll_this_menu() {
    use ambition_platformer2d::menu::{MenuActionActivated, MenuScrollDragged, MenuTabActivated};
    let mut app = scroll_grid_app();
    app.add_message::<MenuTabActivated>();
    app.add_systems(Update, grid_menu_tab_activated.after(grid_menu_nav));
    let menu = crate::menu::test_support::menu_id(app.world());
    let foreign = app.world_mut().spawn_empty().id();
    app.world_mut().write_message(MenuActionActivated {
        menu: foreign,
        action: MenuPageAction::OpenSystemEntry(SystemMenuEntryId::Video),
    });
    app.world_mut().write_message(MenuTabActivated {
        menu: foreign,
        index: 0,
    });
    app.world_mut().write_message(MenuScrollDragged {
        menu: foreign,
        fraction: 1.0,
    });
    app.update();
    assert_eq!(active_tab(&app), MenuPage::System);
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(app.world()).open_entry,
        Some(SystemMenuEntryId::Developer)
    );
    assert_eq!(grid_window_start(&app), None);

    app.world_mut().write_message(MenuScrollDragged {
        menu,
        fraction: 0.0,
    });
    app.world_mut().write_message(MenuScrollDragged {
        menu: foreign,
        fraction: 1.0,
    });
    app.update();
    assert_eq!(grid_window_start(&app), Some(0));
    app.world_mut().write_message(MenuActionActivated {
        menu,
        action: MenuPageAction::OpenSystemEntry(SystemMenuEntryId::Video),
    });
    app.update();
    assert_eq!(
        crate::menu::test_support::menu_component::<KaleidoscopeSystemNav>(app.world()).open_entry,
        Some(SystemMenuEntryId::Video)
    );
}

#[test]
fn an_open_grid_map_follows_the_owner_without_a_map_resource_change() {
    use ambition_platformer2d::platformer::lifecycle::InRoomInstance;
    let mut app = render_app();
    let rooms = crate::menu::test_support::two_room_map(&mut app);
    // Settle the session boundary before opening its menu.
    app.update();
    let body = app.world_mut().query_filtered::<Entity, With<PrimaryPlayer>>().single(app.world()).unwrap();
    app.world_mut().entity_mut(body).insert(InRoomInstance(rooms[0]));
    crate::menu::test_support::inventory_state_mut(app.world_mut()).visible = true;
    crate::menu::test_support::active_pages_mut(app.world_mut()).active = Some(MenuPage::Map);
    app.update();
    let text = |app: &mut App| app.world_mut().query::<&Text>().iter(app.world()).map(|text| text.0.clone()).collect::<Vec<_>>();
    let before = text(&mut app);
    assert!(before.iter().any(|text| text == "Fixture"), "{before:?}");
    assert!(before.iter().any(|text| text == "ALPHA · You are here"), "{before:?}");
    let retained: Vec<_> = app.world_mut().query::<(Entity, &Text)>()
        .iter(app.world())
        .filter(|(_, label)| matches!(label.0.as_str(), "Equipment" | "Fixture" | "ALPHA · You are here"))
        .map(|(entity, label)| (entity, label.0.clone()))
        .collect();
    let menu = crate::menu::test_support::menu_id(app.world());
    for action in [
        ambition_platformer2d::menu::map::browser::MapAction::Pan(1, 0),
        ambition_platformer2d::menu::map::browser::MapAction::Zoom(1),
    ] {
        app.world_mut().write_message(MenuActionActivated { menu, action: MenuPageAction::Map(action) });
        app.update();
    }
    assert_eq!(retained.len(), 3);
    for (entity, label) in retained {
        assert_eq!(app.world().get::<Text>(entity).map(|text| &text.0), Some(&label));
    }
    app.world_mut().entity_mut(body).insert(InRoomInstance(rooms[1]));
    app.update();
    let shown = text(&mut app);
    assert!(shown.iter().any(|text| text == "BETA · You are here"), "{shown:?}");
}

#[test]
fn grid_trees_keep_close_and_retire_with_only_their_own_menu() {
    use ambition_platformer2d::inventory_ui::{InventoryMenu, InventoryUiState};
    use ambition_platformer2d::input::ParticipantId;
    use ambition_platformer2d::menu::MenuSurface;

    let mut app = render_app();
    let first = crate::menu::test_support::menu_id(app.world());
    app.world_mut().get_mut::<InventoryUiState>(first).unwrap().visible = true;
    let second = app.world_mut().spawn((
        crate::menu::MenuInstance,
        InventoryMenu { owner: ParticipantId(1) },
        InventoryUiState { visible: true, ..default() },
        ActiveMenuPages::<MenuPage, MenuPageAction>::default(),
    )).id();
    let roots = |app: &mut App| {
        let mut query = app.world_mut().query_filtered::<(Entity, &MenuSurface), With<GridMenuRoot>>();
        query.iter(app.world()).map(|(entity, owner)| (owner.0, entity)).collect::<std::collections::HashMap<_, _>>()
    };
    app.update();
    app.update();
    let original = roots(&mut app);
    assert_eq!(original.len(), 2);
    let child = app.world().get::<Children>(original[&second]).unwrap()[0];
    app.world_mut().get_mut::<GridMenuTabState>(second).unwrap().last_key = None;
    app.update();
    // A republish changes the live tree: a new one starts its text again.
    assert_eq!(roots(&mut app), original);
    assert!(app.world().get_entity(child).is_ok());

    app.world_mut().get_mut::<InventoryUiState>(second).unwrap().visible = false;
    app.update();
    assert_eq!(roots(&mut app), std::collections::HashMap::from([(first, original[&first])]));
    app.world_mut().get_mut::<InventoryUiState>(second).unwrap().visible = true;
    app.update();
    let reopened = roots(&mut app)[&second];
    let child = app.world().get::<Children>(reopened).unwrap()[0];
    app.world_mut().despawn(second);
    assert!(app.world().get_entity(reopened).is_err());
    assert!(app.world().get_entity(child).is_err());
    assert!(app.world().get_entity(original[&first]).is_ok());
}


#[test]
fn wheel_scrolls_only_the_visible_menu_under_the_mouse() {
    use ambition_platformer2d::input::ParticipantId;
    use ambition_platformer2d::inventory_ui::{InventoryMenu, InventoryUiState};
    use crate::menu::regions::MenuRegion;
    let mut app = scroll_grid_app();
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
    assert_eq!(app.world().get::<GridMenuTabState>(first).unwrap().system_window_start, Some(1));
    assert_eq!(app.world().get::<GridMenuTabState>(second).unwrap().system_window_start, None);
    app.world_mut().get_mut::<Window>(window).unwrap().set_cursor_position(Some(Vec2::new(640.0, 100.0)));
    crate::menu::test_support::wheel(&mut app, -1.0);
    app.update();
    assert_eq!(app.world().get::<GridMenuTabState>(first).unwrap().system_window_start, Some(1));
    assert_eq!(app.world().get::<GridMenuTabState>(second).unwrap().system_window_start, Some(1));
    app.world_mut().get_mut::<InventoryUiState>(second).unwrap().visible = false;
    crate::menu::test_support::wheel(&mut app, -1.0);
    app.update();
    assert_eq!(app.world().get::<GridMenuTabState>(first).unwrap().system_window_start, Some(1));
    assert_eq!(app.world().get::<GridMenuTabState>(second).unwrap().system_window_start, Some(1));
}


#[test]
fn each_menu_publishes_and_refreshes_its_owners_rebind_rows() {
    use ambition_platformer2d::input::{BindingRecipe, BindingOverride, BindingSources, OverrideControl, ParticipantId, SeatBindings};
    use ambition_platformer2d::inventory_ui::{InventoryMenu, InventoryUiState};
    let mut app = render_app();
    app.init_resource::<SeatBindings>();
    let first = crate::menu::test_support::menu_id(app.world());
    app.world_mut().get_mut::<InventoryUiState>(first).unwrap().visible = true;
    app.world_mut().get_mut::<ActiveMenuPages<MenuPage, MenuPageAction>>(first).unwrap().active = Some(MenuPage::System);
    app.world_mut().get_mut::<KaleidoscopeSystemNav>(first).unwrap().open_entry = Some(SystemMenuEntryId::Rebind);
    app.world_mut().spawn((
        crate::menu::MenuInstance,
        InventoryMenu { owner: ParticipantId::SECONDARY },
        InventoryUiState { visible: true, ..default() },
        ActiveMenuPages::<MenuPage, MenuPageAction> { active: Some(MenuPage::System), ..default() },
        KaleidoscopeSystemNav { open_entry: Some(SystemMenuEntryId::Rebind), ..default() },
    ));
    crate::menu::test_support::spawn_binding_participant(&mut app, ParticipantId::PRIMARY,
        ambition_input_opinions::recipe(ambition_platformer2d::input::PresetId::ArrowsZxc).with_sources(BindingSources::KeyboardOnly));
    let mut recipe = ambition_input_opinions::gamepad_only();
    recipe.set_binding_override(BindingOverride { action: "Attack".into(), control: OverrideControl::Button(GamepadButton::North) });
    let person = crate::menu::test_support::spawn_binding_participant(&mut app, ParticipantId::SECONDARY, recipe);
    app.add_systems(Update, (ambition_platformer2d::input::rebuild_maps_from_recipes, ambition_platformer2d::input::publish_seat_bindings).chain().before(crate::menu::system_cache::cache_system_menu));
    let labels = |app: &mut App| app.world_mut().query::<&Text>().iter(app.world()).map(|text| text.0.clone()).collect::<Vec<_>>();
    let roots = |app: &mut App| {
        app.world_mut().query_filtered::<(Entity, &ambition_platformer2d::menu::MenuSurface), With<GridMenuRoot>>()
            .iter(app.world()).map(|(entity, owner)| (owner.0, entity)).collect::<std::collections::HashMap<_, _>>()
    };
    app.update();
    app.update();
    assert!(labels(&mut app).iter().any(|label| label == "Attack: X"));
    assert!(labels(&mut app).iter().any(|label| label == "Attack: Y"));
    let initial = roots(&mut app);
    app.world_mut().resource_mut::<ambition_platformer2d::input::SeatActiveDevices>().mark_primary(ambition_platformer2d::input::ActiveDevice::Mouse);
    app.update();
    assert_eq!(roots(&mut app), initial);

    app.world_mut().get_mut::<BindingRecipe>(person).unwrap().set_binding_override(BindingOverride { action: "Attack".into(), control: OverrideControl::Button(GamepadButton::South) });
    app.update();
    assert!(labels(&mut app).iter().any(|label| label == "Attack: A"));
    assert!(!labels(&mut app).iter().any(|label| label == "Attack: Y"));
    assert!(labels(&mut app).iter().any(|label| label == "Attack: X"), "the other seat's row stays");
    for _ in 0..4 { app.update(); }
    assert_eq!(roots(&mut app), initial);
}

#[test]
fn portrait_navigation_follows_the_published_columns_after_resize() {
    let mut app = grid_app();
    set_frame(&mut app, |frame| frame.inventory = true);
    app.update();
    let menu = crate::menu::test_support::menu_id(app.world());
    app.world_mut().get_mut::<crate::menu::regions::MenuRegion>(menu).unwrap().0 =
        Some(Rect::from_corners(Vec2::ZERO, Vec2::new(400.0, 720.0)));
    let layout = crate::menu::model::InventoryLayout::for_region(
        app.world().get::<crate::menu::regions::MenuRegion>(menu));
    let owned = OwnedItems::default();
    let catalog = ambition_platformer2d::items::test_item_catalog();
    let page = crate::menu::model::build_items_page(
        &ambition_platformer2d::items::Inventory::new(&owned, None), catalog,
        &crate::menu::model::flat_cells(), &Default::default(), layout.for_cells(&crate::menu::model::flat_cells()));
    let cell = |index| page.nodes.iter().find_map(|node| match node {
        MenuNode::Control { rect, action: Some(MenuPageAction::Use(_, item)), .. }
            if item.index() == index => Some(*rect),
        _ => None,
    }).unwrap();
    set_frame(&mut app, |frame| frame.down = true);
    app.update();
    let focus = crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus();
    let MenuFocus::Item(index) = focus else { panic!("cursor left the grid") };
    assert_eq!(cell(index).x, cell(0).x);
    assert!(cell(index).y > cell(0).y);
    app.world_mut().get_mut::<crate::menu::regions::MenuRegion>(menu).unwrap().0 =
        Some(Rect::from_corners(Vec2::ZERO, Vec2::new(1280.0, 720.0)));
    set_frame(&mut app, |frame| frame.down = true);
    app.update();
    assert_eq!(crate::menu::test_support::menu_component::<KaleidoscopeCursor>(app.world()).focus(),
        MenuFocus::Item(index + DEFAULT_COLUMNS));
}
