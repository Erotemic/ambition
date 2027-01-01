use super::*;
use crate::scrollbar_thumb_layout;
use crate::{MenuColor, MenuFocusKey};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Page {
    Inventory,
    System,
    Map,
    Quest,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Action {
    Equip,
    Setting,
}

fn menu_id(world: &World) -> Entity {
    world
        .try_query_filtered::<Entity, With<crate::MenuInteraction<Action>>>()
        .unwrap()
        .single(world)
        .expect("one fixture menu")
}

fn tab_set() -> Vec<BevyUiMenuTabSpec<Page>> {
    vec![
        BevyUiMenuTabSpec::new(Page::Inventory, "Inventory"),
        BevyUiMenuTabSpec::new(Page::System, "System"),
        BevyUiMenuTabSpec::new(Page::Map, "Map"),
        BevyUiMenuTabSpec::new(Page::Quest, "Quest"),
    ]
}

/// A page with two actionable controls + a non-actionable label, and a
/// scrolling scrollbar. Returns the page plus the focus key of the first
/// control so tests can request it focused.
fn sample_page() -> (MenuPageModel<Page, Action>, MenuFocusKey) {
    let mut page = MenuPageModel::new(Page::Inventory, "Inventory", MenuColor::BLUE_PANEL);
    page.text(
        50.0,
        4.0,
        5.0,
        "Inventory",
        MenuTextAlign::Center,
        MenuColor::WHITE,
    );
    let r0 = MenuRect::new(10.0, 20.0, 30.0, 8.0);
    let r1 = MenuRect::new(10.0, 30.0, 30.0, 8.0);
    page.control(
        r0,
        MenuControlKind::Item,
        "Health",
        None,
        false,
        false,
        Some(Action::Equip),
    );
    page.control(
        r1,
        MenuControlKind::Action,
        "Audio",
        None,
        false,
        false,
        Some(Action::Setting),
    );
    // A label with no action (not actionable).
    page.control(
        MenuRect::new(10.0, 40.0, 30.0, 8.0),
        MenuControlKind::Decoration,
        "Label",
        None,
        false,
        false,
        None,
    );
    // A scrolling scrollbar (size < 1 → thumb drawn).
    page.scrollbar(MenuRect::new(92.0, 20.0, 4.0, 60.0), 0.25, 0.5);
    let focus0 = MenuFocusKey::of(MenuControlKind::Action, r0);
    (page, focus0)
}

fn build_app() -> App {
    let mut app = App::new();
    app.world_mut()
        .spawn(crate::MenuInteraction::<Action>::default());
    app.add_plugins(MinimalPlugins);
    app
}

/// Queue the spawn, run one update so the command applies, then assert.
fn spawn_view(app: &mut App, active_tab: usize, focused: Option<MenuFocusKey>) {
    let (page, _) = sample_page();
    let tabs = tab_set();
    app.world_mut().commands().queue(move |world: &mut World| {
        let view = BevyUiMenuView {
            menu: menu_id(world),
            tabs: &tabs,
            active_tab,
            page: &page,
            surface: Vec2::new(1280.0, 720.0),
            focused,
            focused_tab: None,
            theme: Default::default(),
        };
        let mut commands = world.commands();
        spawn_bevy_ui_menu(&mut commands, &view);
    });
    app.update();
}

#[test]
fn spawns_one_tab_button_per_tab_with_active_flagged() {
    let mut app = build_app();
    spawn_view(&mut app, 1, None);

    let mut q = app.world_mut().query::<&BevyUiMenuTab>();
    let mut tabs: Vec<_> = q.iter(app.world()).copied().collect();
    tabs.sort_by_key(|t| t.index);
    assert_eq!(tabs.len(), 4, "one button per tab");
    let active: Vec<usize> = tabs.iter().filter(|t| t.active).map(|t| t.index).collect();
    assert_eq!(active, vec![1], "exactly the active tab is flagged");
}

#[test]
fn selected_and_highlighted_are_distinct_colors() {
    // Highlighted (cursor/hover), selected (equipped/active), and both
    // together must all have different backgrounds.
    let k = MenuControlKind::Item;
    let highlighted = control_bg(&UiTheme::default().colors, k, true, false, false, false);
    let selected = control_bg(&UiTheme::default().colors, k, false, true, false, false);
    let both = control_bg(&UiTheme::default().colors, k, true, true, false, false);
    let plain = control_bg(&UiTheme::default().colors, k, false, false, false, false);
    assert_ne!(highlighted, selected, "highlighted ≠ selected");
    assert_ne!(highlighted, both, "highlighted ≠ selected+highlighted");
    assert_ne!(selected, both, "selected ≠ selected+highlighted");
    assert_ne!(selected, plain, "selected ≠ plain");
    assert_ne!(highlighted, plain, "highlighted ≠ plain");
}

#[test]
fn focused_tab_is_flagged_on_the_tab_button() {
    // When the view reports a focused tab (keyboard on the tab bar), that tab
    // button carries `focused: true` and no other does.
    let mut app = build_app();
    let (page, _) = sample_page();
    let tabs = tab_set();
    app.world_mut().commands().queue(move |world: &mut World| {
        let view = BevyUiMenuView {
            menu: menu_id(world),
            tabs: &tabs,
            active_tab: 0,
            page: &page,
            surface: Vec2::new(1280.0, 720.0),
            focused: None,
            focused_tab: Some(2),
            theme: Default::default(),
        };
        let mut commands = world.commands();
        spawn_bevy_ui_menu(&mut commands, &view);
    });
    app.update();

    let mut q = app.world_mut().query::<&BevyUiMenuTab>();
    let focused: Vec<usize> = q
        .iter(app.world())
        .filter(|t| t.focused)
        .map(|t| t.index)
        .collect();
    assert_eq!(focused, vec![2], "exactly the focused tab is flagged");
}

#[test]
fn controls_present_tagged_with_action_and_focus_key() {
    let mut app = build_app();
    spawn_view(&mut app, 0, None);

    let mut q = app.world_mut().query::<&AmbitionMenuControl<Action>>();
    let controls: Vec<_> = q.iter(app.world()).cloned().collect();
    // 2 actionable + 1 label + 1 scrollbar = 4 control entities.
    assert_eq!(controls.len(), 4);
    let actions: Vec<Action> = controls.iter().filter_map(|c| c.action).collect();
    assert!(actions.contains(&Action::Equip));
    assert!(actions.contains(&Action::Setting));
    // The item control carries the focus key derived from its rect.
    let item = controls
        .iter()
        .find(|c| c.action == Some(Action::Equip))
        .unwrap();
    assert_eq!(
        item.focus,
        MenuFocusKey::of(MenuControlKind::Action, MenuRect::new(10.0, 20.0, 30.0, 8.0))
    );
}

/// The Equip row's entity in the spawned sample page.
fn equip_row(app: &mut App) -> Entity {
    let mut q = app
        .world_mut()
        .query::<(Entity, &AmbitionMenuControl<Action>)>();
    q.iter(app.world())
        .find_map(|(entity, control)| (control.action == Some(Action::Equip)).then_some(entity))
        .expect("sample page has an Equip row")
}

fn set_interaction(app: &mut App, entity: Entity, interaction: PickingInteraction) {
    app.world_mut().entity_mut(entity).insert(interaction);
    app.update();
}

fn pointer_location() -> bevy::picking::pointer::Location {
    bevy::picking::pointer::Location {
        target: bevy::camera::NormalizedRenderTarget::None { width: 1280, height: 720 },
        position: Vec2::ZERO,
    }
}

fn press(app: &mut App, entity: Entity) {
    press_with(app, entity, bevy::picking::pointer::PointerId::Mouse);
}

fn press_with(app: &mut App, entity: Entity, id: bevy::picking::pointer::PointerId) {
    use bevy::picking::{backend::HitData, events::Press, pointer::PointerButton};
    app.world_mut().trigger(Pointer::new(id, pointer_location(), Press {
        button: PointerButton::Primary,
        hit: HitData::new(entity, 0.0, None, None),
        count: 1,
    }, entity));
    app.update();
}

fn release(app: &mut App, entity: Entity) {
    release_with(app, entity, bevy::picking::pointer::PointerId::Mouse);
}

fn release_with(app: &mut App, entity: Entity, id: bevy::picking::pointer::PointerId) {
    use bevy::picking::{backend::HitData, events::Release, pointer::{PointerButton, PointerInput, PointerAction}};
    app.world_mut().trigger(Pointer::new(id, pointer_location(), Release {
        button: PointerButton::Primary,
        hit: HitData::new(entity, 0.0, None, None),
    }, entity));
    app.world_mut().write_message(PointerInput::new(id, pointer_location(), PointerAction::Release(PointerButton::Primary)));
    app.update();
}

fn cancel(app: &mut App) {
    use bevy::picking::pointer::{PointerId, PointerInput, PointerAction};
    app.world_mut().write_message(PointerInput::new(PointerId::Mouse, pointer_location(), PointerAction::Cancel));
    app.update();
}

fn drain_activations(app: &mut App) -> Vec<crate::MenuActionActivated<Action>> {
    app.world_mut()
        .resource_mut::<Messages<crate::MenuActionActivated<Action>>>()
        .drain()
        .collect()
}

#[test]
fn a_row_activates_when_the_pointer_comes_up_on_it_not_when_it_goes_down() {
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    spawn_view(&mut app, 0, None);
    let entity = equip_row(&mut app);

    press(&mut app, entity);
    assert!(
        drain_activations(&mut app).is_empty(),
        "going down on a row is not choosing it"
    );

    // A held touch must not fire while it is held, however many frames pass.
    app.update();
    assert!(drain_activations(&mut app).is_empty());

    // A release names the control under the pointer.
    release(&mut app, entity);
    assert_eq!(
        drain_activations(&mut app),
        vec![crate::MenuActionActivated {
            menu: menu_id(app.world()),
            action: Action::Equip,
        }],
        "coming up on the row is",
    );

    app.update();
    assert!(
        drain_activations(&mut app).is_empty(),
        "and it fires once, not for every frame the pointer rests there"
    );

    // The next press arms again.
    press(&mut app, entity);
    release(&mut app, entity);
    assert_eq!(drain_activations(&mut app).len(), 1);
}

#[test]
fn a_press_that_leaves_the_row_activates_nothing() {
    // A canceled pointer must not activate a row when it returns.
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    spawn_view(&mut app, 0, None);
    let entity = equip_row(&mut app);

    press(&mut app, entity);
    cancel(&mut app);
    assert!(
        drain_activations(&mut app).is_empty(),
        "the pointer left the row; it chose nothing"
    );

    // And the abandoned arm does not fire later when the pointer wanders back.
    release(&mut app, entity);
    assert!(drain_activations(&mut app).is_empty());
}

#[test]
fn an_arm_survives_the_page_respawning_under_the_finger() {
    // The arm is keyed by control, not entity: a page rebuild puts press and
    // release on two different entities for one control.
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    spawn_view(&mut app, 0, None);
    let entity = equip_row(&mut app);
    press(&mut app, entity);

    // The page respawns: every control is a new entity, and for a frame the
    // armed one is not in the world at all.
    let roots: Vec<Entity> = {
        let mut q = app
            .world_mut()
            .query_filtered::<Entity, With<BevyUiMenuRoot>>();
        q.iter(app.world()).collect()
    };
    for root in roots {
        app.world_mut().entity_mut(root).despawn();
    }
    app.update();
    assert!(
        drain_activations(&mut app).is_empty(),
        "a control vanishing is not a release"
    );

    spawn_view(&mut app, 0, None);
    let respawned = equip_row(&mut app);
    assert_ne!(respawned, entity, "the rebuild really did move the entity");
    release(&mut app, respawned);
    assert_eq!(
        drain_activations(&mut app),
        vec![crate::MenuActionActivated {
            menu: menu_id(app.world()),
            action: Action::Equip,
        }],
        "the finger came up on the control it pressed, whatever entity now draws it",
    );
}

#[test]
fn picking_ignores_controls_without_an_action() {
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    spawn_view(&mut app, 0, None);

    let entity = {
        let mut q = app
            .world_mut()
            .query::<(Entity, &AmbitionMenuControl<Action>)>();
        q.iter(app.world())
            .find_map(|(entity, control)| control.action.is_none().then_some(entity))
            .expect("sample page has a disabled decoration row")
    };
    press(&mut app, entity);

    assert!(
        app.world_mut()
            .resource_mut::<Messages<crate::MenuActionActivated<Action>>>()
            .drain()
            .next()
            .is_none(),
        "a pickable row with no action remains non-activating",
    );
}

#[test]
fn a_tab_activates_on_the_way_up_like_every_other_control() {
    // A finger that lands on a tab and slides is moving the page, so tabs
    // activate on release, like rows.
    let mut app = build_app();
    install_bevy_ui_menu_tabs(&mut app);
    spawn_view(&mut app, 0, None);

    let entity = {
        let mut q = app.world_mut().query::<(Entity, &BevyUiMenuTab)>();
        q.iter(app.world())
            .find_map(|(entity, tab)| (tab.index == 2).then_some(entity))
            .expect("sample view has tab 2")
    };
    let drain = |app: &mut App| -> Vec<crate::MenuTabActivated> {
        app.world_mut()
            .resource_mut::<Messages<crate::MenuTabActivated>>()
            .drain()
            .collect()
    };

    press(&mut app, entity);
    assert!(drain(&mut app).is_empty(), "down is not a tab change");

    release(&mut app, entity);
    assert_eq!(
        drain(&mut app),
        vec![crate::MenuTabActivated {
            menu: menu_id(app.world()),
            index: 2
        }]
    );

    // A press that slides off the tab changes nothing.
    press(&mut app, entity);
    cancel(&mut app);
    assert!(drain(&mut app).is_empty(), "the finger left the tab");
}

#[test]
fn focused_control_is_flagged_and_only_one() {
    let mut app = build_app();
    let (_, focus0) = sample_page();
    spawn_view(&mut app, 0, Some(focus0));

    let mut focused_q = app
        .world_mut()
        .query::<(&BevyUiMenuFocused, &AmbitionMenuControl<Action>)>();
    let flagged: Vec<_> = focused_q.iter(app.world()).collect();
    assert_eq!(flagged.len(), 1, "exactly one focused control");
    assert_eq!(flagged[0].1.action, Some(Action::Equip));

    let mut vs_q = app
        .world_mut()
        .query::<(&BevyUiMenuFocused, &MenuVisualState)>();
    let (_, vs) = vs_q.single(app.world()).unwrap();
    assert!(vs.focused, "focused control's visual state is focused");
}

#[test]
fn scrollbar_spawns_track_and_thumb_with_right_fraction() {
    let mut app = build_app();
    spawn_view(&mut app, 0, None);

    let mut bar_q = app.world_mut().query::<&BevyUiMenuScrollbar>();
    let bars: Vec<_> = bar_q.iter(app.world()).copied().collect();
    assert_eq!(bars.len(), 1, "one scrollbar track");
    assert_eq!(
        bars[0].thumb,
        ScrollThumb {
            start: 0.25,
            size: 0.5
        }
    );

    let mut thumb_q = app
        .world_mut()
        .query_filtered::<&Pickable, With<BevyUiMenuScrollbarThumb>>();
    let thumbs: Vec<_> = thumb_q.iter(app.world()).collect();
    assert_eq!(thumbs.len(), 1, "a scrolling scrollbar draws a thumb");
    // The thumb is not pickable, so a grab on it falls through to the track;
    // otherwise click-drag breaks.
    assert!(
        !thumbs[0].is_hoverable && !thumbs[0].should_block_lower,
        "scrollbar thumb must be Pickable::IGNORE so the track owns the drag",
    );
}

#[test]
fn full_size_scrollbar_draws_no_thumb() {
    let mut app = build_app();
    let mut page: MenuPageModel<Page, Action> =
        MenuPageModel::new(Page::System, "System", MenuColor::BLUE_PANEL);
    // size >= 1 → list fits → no thumb.
    page.scrollbar(MenuRect::new(92.0, 20.0, 4.0, 60.0), 0.0, 1.0);
    let tabs = tab_set();
    app.world_mut().commands().queue(move |world: &mut World| {
        let view = BevyUiMenuView {
            menu: menu_id(world),
            tabs: &tabs,
            active_tab: 1,
            page: &page,
            surface: Vec2::new(1280.0, 720.0),
            focused: None,
            focused_tab: None,
            theme: Default::default(),
        };
        let mut commands = world.commands();
        spawn_bevy_ui_menu(&mut commands, &view);
    });
    app.update();

    let mut bar_q = app.world_mut().query::<&BevyUiMenuScrollbar>();
    assert_eq!(bar_q.iter(app.world()).count(), 1);
    let mut thumb_q = app.world_mut().query::<&BevyUiMenuScrollbarThumb>();
    assert_eq!(
        thumb_q.iter(app.world()).count(),
        0,
        "a non-scrolling list draws no thumb"
    );
}

#[test]
fn item_cell_with_icon_spawns_an_image_node() {
    // An owned item cell with an icon path renders an `ImageNode` when an
    // `AssetServer` is available, like the cube.
    let mut app = App::new();
    app.world_mut()
        .spawn(crate::MenuInteraction::<Action>::default());
    app.add_plugins(MinimalPlugins)
        .add_plugins(bevy::asset::AssetPlugin::default())
        .init_asset::<Image>();

    let mut page: MenuPageModel<Page, Action> =
        MenuPageModel::new(Page::Inventory, "Inventory", MenuColor::BLUE_PANEL);
    page.control_with_icon(
        MenuRect::new(10.0, 20.0, 12.0, 12.0),
        MenuControlKind::Item,
        "Health",
        None,
        Some("items/health.png"),
        false,
        false,
        Some(Action::Equip),
    );
    let tabs = tab_set();
    app.world_mut().commands().queue(move |world: &mut World| {
        let view = BevyUiMenuView {
            menu: menu_id(world),
            tabs: &tabs,
            active_tab: 0,
            page: &page,
            surface: Vec2::new(1280.0, 720.0),
            focused: None,
            focused_tab: None,
            theme: Default::default(),
        };
        let assets = world.get_resource::<AssetServer>().cloned();
        let mut commands = world.commands();
        spawn_bevy_ui_menu_with_assets(&mut commands, &view, assets.as_ref());
    });
    app.update();

    let mut icon_q = app.world_mut().query::<&ImageNode>();
    assert_eq!(
        icon_q.iter(app.world()).count(),
        1,
        "an item cell with an icon spawns one ImageNode"
    );
}

/// A row has its name beside its picture, and draws one part of the sheet.
#[test]
fn a_picture_row_draws_its_part_of_the_sheet_and_its_name() {
    let mut app = build_app();
    app.add_plugins(bevy::asset::AssetPlugin::default()).init_asset::<Image>();
    let mut page = MenuPageModel::new(Page::Inventory, "Runner", MenuColor::BLACK);
    page.picture_row(MenuRect::new(23.0, 31.0, 54.0, 14.0), "Sanic", Some("sanic.png".into()), Some((64, 0, 32, 48)), Some(Action::Equip));
    app.world_mut().commands().queue(move |world: &mut World| {
        let view = BevyUiMenuView {
            menu: menu_id(world),
            tabs: &tab_set(),
            active_tab: 0,
            page: &page,
            surface: Vec2::new(1280.0, 720.0),
            focused: None,
            focused_tab: None,
            theme: Default::default(),
        };
        let assets = world.resource::<AssetServer>().clone();
        spawn_bevy_ui_menu_with_assets(&mut world.commands(), &view, Some(&assets));
    });
    app.update();
    let picture = app.world_mut().query::<&ImageNode>().single(app.world()).unwrap();
    assert_eq!(picture.rect, Some(Rect::new(64.0, 0.0, 96.0, 48.0)));
    assert!(app.world_mut().query::<&Text>().iter(app.world()).any(|text| text.0 == "Sanic"));
}

#[test]
fn item_cell_without_assets_falls_back_to_label() {
    // With no AssetServer (the headless path), an icon cell renders its label
    // and no ImageNode.
    let mut app = build_app();
    let mut page: MenuPageModel<Page, Action> =
        MenuPageModel::new(Page::Inventory, "Inventory", MenuColor::BLUE_PANEL);
    page.control_with_icon(
        MenuRect::new(10.0, 20.0, 12.0, 12.0),
        MenuControlKind::Item,
        "Health",
        None,
        Some("items/health.png"),
        false,
        false,
        Some(Action::Equip),
    );
    let tabs = tab_set();
    app.world_mut().commands().queue(move |world: &mut World| {
        let view = BevyUiMenuView {
            menu: menu_id(world),
            tabs: &tabs,
            active_tab: 0,
            page: &page,
            surface: Vec2::new(1280.0, 720.0),
            focused: None,
            focused_tab: None,
            theme: Default::default(),
        };
        let mut commands = world.commands();
        spawn_bevy_ui_menu(&mut commands, &view);
    });
    app.update();

    let mut icon_q = app.world_mut().query::<&ImageNode>();
    assert_eq!(
        icon_q.iter(app.world()).count(),
        0,
        "no assets → no ImageNode"
    );
}

#[test]
fn thumb_layout_clamps_and_places_within_track() {
    // Top window → thumb at top.
    let (top, h) = scrollbar_thumb_layout(ScrollThumb {
        start: 0.0,
        size: 0.5,
    });
    assert!(top.abs() < 1e-6);
    assert!((h - 0.5).abs() < 1e-6);
    // Bottom window → thumb flush with bottom (top == 1 - height).
    let (top, h) = scrollbar_thumb_layout(ScrollThumb {
        start: 1.0,
        size: 0.5,
    });
    assert!((top + h - 1.0).abs() < 1e-6);
    // Tiny thumb floored grabbable.
    let (_, h) = scrollbar_thumb_layout(ScrollThumb {
        start: 0.5,
        size: 0.0,
    });
    assert!(h >= 0.08 - 1e-6);
}

/// The track-rect to fraction mapping the scrollbar observers use: top is 0,
/// middle 0.5, bottom 1; off the ends clamps; a zero-height (unmeasured)
/// track gives `None`.
#[test]
fn scrollbar_fraction_maps_pointer_into_track() {
    // Track spans screen y in [100, 300] (top 100, height 200).
    assert_eq!(scrollbar_fraction_from_rect(100.0, 200.0, 100.0), Some(0.0));
    assert_eq!(scrollbar_fraction_from_rect(100.0, 200.0, 200.0), Some(0.5));
    assert_eq!(scrollbar_fraction_from_rect(100.0, 200.0, 300.0), Some(1.0));
    // Off the ends clamps into 0..=1.
    assert_eq!(scrollbar_fraction_from_rect(100.0, 200.0, 50.0), Some(0.0));
    assert_eq!(scrollbar_fraction_from_rect(100.0, 200.0, 999.0), Some(1.0));
    // An unmeasured track (no layout pass yet) yields None.
    assert_eq!(scrollbar_fraction_from_rect(0.0, 0.0, 50.0), None);
}

/// A centered line is centered on its container, not anchored at the center.
///
/// A text node with no width shrinks to its content, so `left: Percent(50)`
/// puts its left edge at the middle, and `Justify::Center` inside a box as
/// wide as the line does nothing. The line would draw to the right.
#[test]
fn a_centred_text_node_spans_its_container_instead_of_starting_at_the_anchor() {
    use super::spawn::text_node;
    use bevy::ui::Val;

    let centred = text_node(50.0, 92.0, MenuTextAlign::Center);
    assert_eq!(
        (centred.left, centred.width),
        (Val::Percent(0.0), Val::Percent(100.0)),
        "a centred line must SPAN the container so justification has room to \
         centre it; anchoring at 50% makes `Justify::Center` a no-op"
    );

    // Right-aligned text ends at its anchor.
    let right = text_node(90.0, 10.0, MenuTextAlign::Right);
    assert_eq!(
        (right.left, right.width),
        (Val::Percent(0.0), Val::Percent(90.0))
    );

    // Left is the one case where the anchor is a left edge.
    let left = text_node(12.0, 10.0, MenuTextAlign::Left);
    assert_eq!(left.left, Val::Percent(12.0));
}

/// The Setting row's entity in the spawned sample page.
fn setting_row(app: &mut App) -> Entity {
    let mut q = app
        .world_mut()
        .query::<(Entity, &AmbitionMenuControl<Action>)>();
    q.iter(app.world())
        .find_map(|(entity, control)| (control.action == Some(Action::Setting)).then_some(entity))
        .expect("sample page has a Setting row")
}

/// One tap: press, then release over the same row.
fn tap(app: &mut App, entity: Entity) -> Vec<crate::MenuActionActivated<Action>> {
    press(app, entity);
    release(app, entity);
    drain_activations(app)
}

#[test]
fn the_destructive_guard_reaches_a_pointer_menu_and_leaves_its_neighbours_alone() {
    // `MenuTapMode::SingleTapWithDestructiveGuard` is the default. Menus drawn
    // by this bridge (including the pause menu's Quit rows) must honor it.
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    // No `UserSettings` resource: absent is the default policy, which is the
    // one under test.
    app.insert_resource(crate::MenuDestructiveActions::<Action>::new(|action| {
        matches!(action, Action::Equip)
    }));
    spawn_view(&mut app, 0, None);
    let equip = equip_row(&mut app);
    let setting = setting_row(&mut app);

    assert_eq!(
        tap(&mut app, setting),
        vec![crate::MenuActionActivated {
            menu: menu_id(app.world()),
            action: Action::Setting
        }],
        "a reversible row still costs one tap; a guard everywhere is only a tax"
    );

    assert!(
        tap(&mut app, equip).is_empty(),
        "the first tap on the destructive row arms it and nothing more"
    );
    assert_eq!(
        tap(&mut app, equip),
        vec![crate::MenuActionActivated {
            menu: menu_id(app.world()),
            action: Action::Equip
        }],
        "the second tap on the SAME row is the answer to the guard"
    );

    // The arm does not survive a visit elsewhere: an armed Quit the user left
    // must not fire on their return tap.
    assert!(tap(&mut app, equip).is_empty(), "arm again");
    assert_eq!(tap(&mut app, setting).len(), 1);
    assert!(
        tap(&mut app, equip).is_empty(),
        "touching another row abandoned the pending confirm"
    );
}

/// Two rows that do the same thing are still two rows.
///
/// The destructive arm is keyed by `MenuFocusKey`, not by action. Keyed by
/// action, arming destructive row A would let row B (with an equal action)
/// fire on its first tap. In a pause menu, that is Quit to Desktop answering
/// a guard armed somewhere else.
#[test]
fn two_destructive_rows_with_the_same_action_arm_separately() {
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    app.insert_resource(crate::MenuDestructiveActions::<Action>::new(|action| {
        matches!(action, Action::Equip)
    }));

    // A page whose two actionable rows carry ONE action and two focus keys.
    let mut page = MenuPageModel::new(Page::Inventory, "Twins", MenuColor::BLUE_PANEL);
    let a = MenuRect::new(10.0, 20.0, 30.0, 8.0);
    let b = MenuRect::new(10.0, 30.0, 30.0, 8.0);
    for rect in [a, b] {
        page.control(
            rect,
            MenuControlKind::Action,
            "Quit",
            None,
            false,
            false,
            Some(Action::Equip),
        );
    }
    let tabs = tab_set();
    app.world_mut().commands().queue(move |world: &mut World| {
        let view = BevyUiMenuView {
            menu: menu_id(world),
            tabs: &tabs,
            active_tab: 0,
            page: &page,
            surface: Vec2::new(1280.0, 720.0),
            focused: None,
            focused_tab: None,
            theme: Default::default(),
        };
        let mut commands = world.commands();
        spawn_bevy_ui_menu(&mut commands, &view);
    });
    app.update();

    let (key_a, key_b) = (MenuFocusKey::of(MenuControlKind::Action, a), MenuFocusKey::of(MenuControlKind::Action, b));
    assert_ne!(key_a, key_b, "the two rows must be distinguishable at all");
    let row = |app: &mut App, key: MenuFocusKey| {
        let mut q = app
            .world_mut()
            .query::<(Entity, &AmbitionMenuControl<Action>)>();
        q.iter(app.world())
            .find_map(|(entity, control)| (control.focus == key).then_some(entity))
            .expect("both twin rows are in the world")
    };
    let (row_a, row_b) = (row(&mut app, key_a), row(&mut app, key_b));

    assert!(tap(&mut app, row_a).is_empty(), "A's first tap arms A");
    assert!(
        tap(&mut app, row_b).is_empty(),
        "B fired on its FIRST tap because it does the same thing as the armed A"
    );
    assert_eq!(
        tap(&mut app, row_b).len(),
        1,
        "B's own second tap is what answers B's guard"
    );
}

/// The list scrolls between the two taps, so another destructive action is
/// under the same place. It asks for its own second tap.
#[test]
fn an_armed_place_does_not_confirm_the_action_that_scrolled_into_it() {
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    app.insert_resource(crate::MenuDestructiveActions::<Action>::new(|_| true));
    spawn_view(&mut app, 0, None);
    let row = equip_row(&mut app);
    assert!(tap(&mut app, row).is_empty());
    app.world_mut().get_mut::<AmbitionMenuControl<Action>>(row).unwrap().action = Some(Action::Setting);
    assert!(tap(&mut app, row).is_empty(), "the new action was confirmed by the old one's tap");
    assert_eq!(tap(&mut app, row).len(), 1);
}

#[test]
fn a_menu_that_registers_no_destructive_rows_is_unguarded() {
    // The default for every host: a menu with no irreversible row registers
    // nothing and keeps single-tap.
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    spawn_view(&mut app, 0, None);
    let equip = equip_row(&mut app);

    assert_eq!(
        tap(&mut app, equip).len(),
        1,
        "no registration, no guard, one tap"
    );
}

#[test]
fn single_tap_mode_answers_for_the_destructive_row_too() {
    // The guard follows the user's setting. A user who chose `SingleTap` gets
    // no second tap, even on Quit.
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    app.insert_resource(crate::MenuDestructiveActions::<Action>::new(|action| {
        matches!(action, Action::Equip)
    }));
    let mut settings = ambition_persistence::settings::UserSettings::default();
    settings.controls.menu_tap_mode = ambition_input::settings::MenuTapMode::SingleTap;
    app.insert_resource(settings);
    spawn_view(&mut app, 0, None);
    let equip = equip_row(&mut app);

    assert_eq!(
        tap(&mut app, equip).len(),
        1,
        "the configured policy wins over the row's riskiness"
    );
}

/// The tab bar republishes (respawns its nodes) constantly, so a press and
/// its release often land on different entities with the same tab index.
/// The press must survive that. The release arm matches on the tab index,
/// which a respawn keeps; this test pins that.
#[test]
fn a_press_that_survives_a_tab_bar_republish_still_activates() {
    let mut app = build_app();
    install_bevy_ui_menu_tabs(&mut app);
    spawn_view(&mut app, 0, None);

    let tab_of = |app: &mut App, index: usize| -> Entity {
        let mut q = app.world_mut().query::<(Entity, &BevyUiMenuTab)>();
        q.iter(app.world())
            .find_map(|(entity, tab)| (tab.index == index).then_some(entity))
            .expect("the sample view has this tab")
    };
    let drain = |app: &mut App| -> Vec<crate::MenuTabActivated> {
        app.world_mut()
            .resource_mut::<Messages<crate::MenuTabActivated>>()
            .drain()
            .collect()
    };

    let pressed = tab_of(&mut app, 2);
    press(&mut app, pressed);
    assert!(drain(&mut app).is_empty(), "premise: down is not a tab change");

    // The republish: this tab's node is despawned and rebuilt, so the release
    // lands on a different entity with the same index.
    app.world_mut().despawn(pressed);
    let menu = menu_id(app.world());
    let fresh = app
        .world_mut()
        .spawn((
            crate::MenuSurface(menu),
            Button,
            PickingInteraction::None,
            BevyUiMenuTab {
                index: 2,
                active: false,
                focused: false,
            },
        ))
        .id();
    app.update();
    assert_ne!(fresh, pressed, "premise: the republish produced a new entity");

    release(&mut app, fresh);
    assert_eq!(
        drain(&mut app).into_iter().map(|m| m.index).collect::<Vec<_>>(),
        vec![2],
        "a press that survived a republish must still activate the tab it began on"
    );
}

// --- Hover is a third state (Q70) -------------------------------------------
//
// These tests set `PickingInteraction` directly. That is reliable only in this
// crate-level harness: a full Bevy host runs the UI focus system, which
// rewrites `PickingInteraction` from the real pointer.

/// The spawned tab with `index`.
fn tab_entity(app: &mut App, index: usize) -> Entity {
    let mut q = app.world_mut().query::<(Entity, &BevyUiMenuTab)>();
    q.iter(app.world())
        .find_map(|(entity, tab)| (tab.index == index).then_some(entity))
        .expect("the sample view has this tab")
}

fn background(app: &App, entity: Entity) -> Color {
    app.world()
        .get::<BackgroundColor>(entity)
        .expect("a styled node")
        .0
}

fn border(app: &App, entity: Entity) -> (UiRect, Color) {
    let node = app.world().get::<Node>(entity).expect("a node");
    let color = app
        .world()
        .get::<BorderColor>(entity)
        .expect("a border")
        .top;
    (node.border, color)
}

/// A tab strip with tab 1 active and keyboard focus on tab 2, with the
/// restyle systems a host installs.
fn tab_app() -> App {
    let mut app = build_app();
    install_bevy_ui_menu_tabs(&mut app);
    let (page, _) = sample_page();
    let tabs = tab_set();
    app.world_mut().commands().queue(move |world: &mut World| {
        let view = BevyUiMenuView {
            menu: menu_id(world),
            tabs: &tabs,
            active_tab: 1,
            page: &page,
            surface: Vec2::new(1280.0, 720.0),
            focused: None,
            focused_tab: Some(2),
            theme: Default::default(),
        };
        let mut commands = world.commands();
        spawn_bevy_ui_menu(&mut commands, &view);
    });
    app.update();
    app
}

#[test]
fn a_hovered_tab_draws_the_hover_style() {
    let mut app = tab_app();
    // Tab 3 is neither active (1) nor focused (2).
    let tab = tab_entity(&mut app, 3);
    let resting = background(&app, tab);
    assert_eq!(resting, tab_bg(&UiTheme::default().colors, false, false));

    set_interaction(&mut app, tab, PickingInteraction::Hovered);
    let hovered = background(&app, tab);
    assert_eq!(hovered, tab_bg(&UiTheme::default().colors, false, true), "the hover restyle ran");
    assert_ne!(hovered, resting, "hover differs from resting");
    assert_ne!(hovered, tab_bg(&UiTheme::default().colors, true, false), "hover differs from selected");
    assert_ne!(
        hovered, ink(UiTheme::default().colors.cursor_bright),
        "hover does not reuse the focus color"
    );
    assert_eq!(
        border(&app, tab).1,
        Color::NONE,
        "hover draws no focus ring"
    );

    set_interaction(&mut app, tab, PickingInteraction::None);
    assert_eq!(
        background(&app, tab),
        resting,
        "leaving restores the rest style"
    );
}

#[test]
fn hovering_a_tab_does_not_move_focus_or_selection() {
    let mut app = tab_app();
    let active = tab_entity(&mut app, 1);
    let focused = tab_entity(&mut app, 2);
    let other = tab_entity(&mut app, 0);
    let focus_ring = border(&app, focused);
    let active_fill = background(&app, active);

    set_interaction(&mut app, other, PickingInteraction::Hovered);

    let flags = |app: &mut App| {
        let mut q = app.world_mut().query::<&BevyUiMenuTab>();
        let mut tabs: Vec<_> = q.iter(app.world()).copied().collect();
        tabs.sort_by_key(|t| t.index);
        tabs.iter()
            .map(|t| (t.active, t.focused))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        flags(&mut app),
        vec![(false, false), (true, false), (false, true), (false, false)],
        "a hover moved the active tab or the keyboard focus"
    );
    assert_eq!(
        border(&app, focused),
        focus_ring,
        "the focus ring stays on tab 2"
    );
    assert_eq!(
        background(&app, active),
        active_fill,
        "the active fill stays on tab 1"
    );
    assert_eq!(
        background(&app, other),
        tab_bg(&UiTheme::default().colors, false, true),
        "tab 0 is hovered"
    );
}

#[test]
fn a_hovered_selected_or_focused_tab_keeps_its_own_style() {
    let mut app = tab_app();
    let active = tab_entity(&mut app, 1);
    let focused = tab_entity(&mut app, 2);
    let focus_ring = border(&app, focused);
    assert_eq!(focus_ring.0, UiRect::all(Val::Px(TAB_FOCUS_RING_PX)));
    assert_eq!(focus_ring.1, ink(UiTheme::default().colors.cursor_bright));

    set_interaction(&mut app, active, PickingInteraction::Hovered);
    let hovered_active = background(&app, active);
    assert_eq!(hovered_active, tab_bg(&UiTheme::default().colors, true, true));
    assert_ne!(
        hovered_active,
        tab_bg(&UiTheme::default().colors, false, true),
        "a hovered active tab still reads as the active tab, not as a hovered plain one"
    );

    set_interaction(&mut app, active, PickingInteraction::None);
    set_interaction(&mut app, focused, PickingInteraction::Hovered);
    assert_eq!(
        border(&app, focused),
        focus_ring,
        "a hovered focused tab keeps its focus ring"
    );
    assert_eq!(background(&app, focused), tab_bg(&UiTheme::default().colors, false, true));
}

/// The Setting row's entity in the spawned sample page.
fn setting_row_entity(app: &mut App) -> Entity {
    let mut q = app
        .world_mut()
        .query::<(Entity, &AmbitionMenuControl<Action>)>();
    q.iter(app.world())
        .find_map(|(entity, control)| (control.action == Some(Action::Setting)).then_some(entity))
        .expect("sample page has a Setting row")
}

fn visual(app: &App, entity: Entity) -> MenuVisualState {
    *app.world()
        .get::<MenuVisualState>(entity)
        .expect("a control")
}

#[test]
fn a_hovered_row_is_hovered_not_focused() {
    // Keyboard focus on Equip (A); the pointer over Setting (B).
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    let (_, focus0) = sample_page();
    spawn_view(&mut app, 0, Some(focus0));
    let a = equip_row(&mut app);
    let b = setting_row_entity(&mut app);
    let b_resting = background(&app, b);
    let a_focused = background(&app, a);

    set_interaction(&mut app, b, PickingInteraction::Hovered);

    let (va, vb) = (visual(&app, a), visual(&app, b));
    assert!(va.focused && !va.hovered, "A keeps focus: {va:?}");
    assert!(
        vb.hovered && !vb.focused && !vb.selected,
        "B is only hovered: {vb:?}"
    );
    assert!(app.world().get::<BevyUiMenuFocused>(a).is_some());
    assert!(app.world().get::<BevyUiMenuFocused>(b).is_none());
    assert_eq!(background(&app, a), a_focused, "A still draws focused");
    let kind = MenuControlKind::Action;
    assert_eq!(
        background(&app, b),
        control_bg(&UiTheme::default().colors, kind, false, false, true, false)
    );
    assert_ne!(background(&app, b), b_resting, "hover differs from resting");
    assert_ne!(
        background(&app, b),
        a_focused,
        "hover does not reuse the focus color"
    );

    set_interaction(&mut app, b, PickingInteraction::None);
    assert!(!visual(&app, b).hovered);
    assert_eq!(background(&app, b), b_resting);
}

#[test]
fn hover_keeps_the_four_control_styles_apart() {
    let k = MenuControlKind::Item;
    for important in [false, true] {
        for (focused, selected) in [(false, false), (true, false), (false, true), (true, true)] {
            let rest = control_bg(&UiTheme::default().colors, k, focused, selected, false, important);
            let hovered = control_bg(&UiTheme::default().colors, k, focused, selected, true, important);
            assert_ne!(
                rest, hovered,
                "hover is visible on {focused}/{selected}/{important}"
            );
        }
    }
    // A hovered plain control looks like none of the other states.
    let hovered_plain = control_bg(&UiTheme::default().colors, k, false, false, true, false);
    for other in [
        control_bg(&UiTheme::default().colors, k, false, false, false, false),
        control_bg(&UiTheme::default().colors, k, true, false, false, false),
        control_bg(&UiTheme::default().colors, k, false, true, false, false),
        control_bg(&UiTheme::default().colors, k, true, true, false, false),
    ] {
        assert_ne!(hovered_plain, other);
    }
    // Hover lightens the fill and keeps the colour of its role.
    let theme = UiTheme::default().colors;
    for (hovered, role) in [
        (control_bg(&theme, k, false, true, true, false), theme.row_chosen),
        (control_bg(&theme, k, true, false, true, false), theme.cursor),
    ] {
        let hovered = hovered.to_srgba();
        for (now, was) in [hovered.red, hovered.green, hovered.blue].into_iter().zip(role) {
            assert!(now >= was && now - was < 0.3, "{hovered:?} is {role:?}, lighter");
        }
    }
}

/// The colour of the text of a control.
fn text_color(app: &App, control: Entity) -> Color {
    let mut pending = vec![control];
    while let Some(entity) = pending.pop() {
        if let Some(color) = app.world().get::<TextColor>(entity) { return color.0; }
        if let Some(children) = app.world().get::<Children>(entity) { pending.extend(children.iter()); }
    }
    panic!("the control has no label")
}

/// A host can move the focus without a respawn (the launcher's cursor does):
/// the text must follow the background, or it is light text on gold.
#[test]
fn a_focus_that_comes_after_the_spawn_darkens_the_text() {
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    spawn_view(&mut app, 0, None);
    let row = setting_row_entity(&mut app);
    let light = text_color(&app, row);
    assert_ne!(light, ink(UiTheme::default().colors.text_on_cursor), "premise: a row with no focus has light text");

    app.world_mut().get_mut::<MenuVisualState>(row).expect("a control").focused = true;
    app.update();
    assert_eq!(background(&app, row), control_bg(&UiTheme::default().colors, MenuControlKind::Action, true, false, false, false), "premise: gold");
    assert_eq!(text_color(&app, row), ink(UiTheme::default().colors.text_on_cursor), "the text of a row that took the focus in place");

    app.world_mut().get_mut::<MenuVisualState>(row).expect("a control").focused = false;
    app.update();
    assert_eq!(text_color(&app, row), light, "the text of a row that lost the focus");
}

#[test]
fn hovering_a_selected_row_does_not_move_the_selection() {
    // Equip is selected (an equipped item); Setting is hovered.
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    let mut page = MenuPageModel::new(Page::Inventory, "Inventory", MenuColor::BLUE_PANEL);
    page.control(
        MenuRect::new(10.0, 20.0, 30.0, 8.0),
        MenuControlKind::Item,
        "Health",
        None,
        true,
        false,
        Some(Action::Equip),
    );
    page.control(
        MenuRect::new(10.0, 30.0, 30.0, 8.0),
        MenuControlKind::Action,
        "Audio",
        None,
        false,
        false,
        Some(Action::Setting),
    );
    let tabs = tab_set();
    app.world_mut().commands().queue(move |world: &mut World| {
        let view = BevyUiMenuView {
            menu: menu_id(world),
            tabs: &tabs,
            active_tab: 0,
            page: &page,
            surface: Vec2::new(1280.0, 720.0),
            focused: None,
            focused_tab: None,
            theme: Default::default(),
        };
        let mut commands = world.commands();
        spawn_bevy_ui_menu(&mut commands, &view);
    });
    app.update();
    let selected = equip_row(&mut app);
    let other = setting_row_entity(&mut app);
    let teal = control_bg(&UiTheme::default().colors, MenuControlKind::Item, false, true, false, false);
    assert_eq!(
        background(&app, selected),
        teal,
        "selected-only spawns teal"
    );
    assert!(!visual(&app, selected).focused, "selected is not focus");

    set_interaction(&mut app, other, PickingInteraction::Hovered);
    assert!(visual(&app, selected).selected, "the selection stayed");
    assert!(!visual(&app, other).selected, "the hover did not select");
    assert_eq!(
        background(&app, selected),
        teal,
        "the selected style stayed"
    );

    // Hovering the selected row itself keeps it recognizably selected.
    set_interaction(&mut app, other, PickingInteraction::None);
    set_interaction(&mut app, selected, PickingInteraction::Hovered);
    assert_eq!(
        background(&app, selected),
        control_bg(&UiTheme::default().colors, MenuControlKind::Item, false, true, true, false),
        "a restyle draws the selected control as selected, not as focused"
    );
}

fn drain_previews(app: &mut App) -> Vec<crate::MenuActionPreviewed<Action>> {
    app.world_mut()
        .resource_mut::<Messages<crate::MenuActionPreviewed<Action>>>()
        .drain()
        .collect()
}

#[test]
fn a_menu_reopened_under_a_resting_pointer_previews_its_row_again() {
    // The flat menu's readers sleep while no menu control exists. The frame
    // after the last one goes they still run once, so the hover edge resets.
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    spawn_view(&mut app, 0, None);
    let row = equip_row(&mut app);
    set_interaction(&mut app, row, PickingInteraction::Hovered);
    assert_eq!(drain_previews(&mut app).len(), 1);

    let roots: Vec<Entity> = app
        .world_mut()
        .query_filtered::<Entity, With<BevyUiMenuRoot>>()
        .iter(app.world())
        .collect();
    for root in roots {
        app.world_mut().entity_mut(root).despawn();
    }
    app.update();
    app.update();

    // The reopened row is hovered by the first frame its readers see it (the
    // focus pass can run between the spawn and them).
    let (page, _) = sample_page();
    let tabs = tab_set();
    app.world_mut().commands().queue(move |world: &mut World| {
        let view = BevyUiMenuView {
            menu: menu_id(world),
            tabs: &tabs,
            active_tab: 0,
            page: &page,
            surface: Vec2::new(1280.0, 720.0),
            focused: None,
            focused_tab: None,
            theme: Default::default(),
        };
        spawn_bevy_ui_menu(&mut world.commands(), &view);
        world.flush();
        let row = world
            .query::<(Entity, &AmbitionMenuControl<Action>)>()
            .iter(world)
            .find_map(|(entity, control)| (control.action == Some(Action::Equip)).then_some(entity))
            .expect("sample page has an Equip row");
        world.entity_mut(row).insert(PickingInteraction::Hovered);
    });
    app.update();
    assert_eq!(
        drain_previews(&mut app),
        vec![crate::MenuActionPreviewed {
            menu: menu_id(app.world()),
            action: Action::Equip,
        }],
        "the reopened menu's hovered row is a new hover",
    );
}

/// A page with one LOCKED item cell (greyed out, action kept) and one owned
/// cell, spawned with the cursor on cell `focus` (or nowhere), with the
/// restyle systems a host installs. Returns the app and the locked control.
fn greyed_out_cell_app(focus: Option<usize>) -> (App, Entity) {
    let page = crate::ItemsOnlyPageSpec::new(Page::Inventory, "Items")
        .with_cell(crate::InventoryItemNode::unowned(0, "Locked").action(Action::Equip))
        .with_cell(crate::InventoryItemNode::new(1, "Owned").action(Action::Setting))
        .into_page_model();
    let rects: Vec<MenuRect> = page
        .nodes
        .iter()
        .filter_map(|node| match node {
            MenuNode::Control { kind: MenuControlKind::Item, rect, .. } => Some(*rect),
            _ => None,
        })
        .collect();
    let focused = focus.map(|index| MenuFocusKey::of(MenuControlKind::Item, rects[index]));
    let mut app = build_app();
    install_bevy_ui_menu_tabs(&mut app);
    let tabs = tab_set();
    app.world_mut().commands().queue(move |world: &mut World| {
        let view = BevyUiMenuView {
            menu: menu_id(world),
            tabs: &tabs,
            active_tab: 0,
            page: &page,
            surface: Vec2::new(1280.0, 720.0),
            focused,
            focused_tab: None,
            theme: Default::default(),
        };
        let mut commands = world.commands();
        spawn_bevy_ui_menu(&mut commands, &view);
    });
    app.update();
    let mut q = app.world_mut().query::<(Entity, &AmbitionMenuControl<Action>)>();
    let locked = q
        .iter(app.world())
        .find_map(|(entity, control)| (control.action == Some(Action::Equip)).then_some(entity))
        .expect("the locked cell keeps its action, so it is a control the cursor can reach");
    (app, locked)
}

/// ⭐ THE CURSOR IS DRAWN ON A GREYED-OUT CELL (Jon, 2026-10-30: "make sure
/// that there is a cursor ... even if you can't equip the item / it is grayed
/// out"). A locked item is grey while the cursor is elsewhere, and draws the
/// focus highlight when the cursor is on it: at the spawn, and when the
/// cursor moves onto it and off it again.
#[test]
fn a_greyed_out_cell_draws_the_cursor_when_it_has_it() {
    let grey = to_color(UiTheme::default().colors.row_off.into());
    let focus = control_bg(&UiTheme::default().colors, MenuControlKind::Item, true, false, false, false);

    let (app, locked) = greyed_out_cell_app(Some(1));
    assert_eq!(background(&app, locked), grey, "the cursor is elsewhere: the locked cell is grey");

    let (mut app, locked) = greyed_out_cell_app(Some(0));
    assert!(visual(&app, locked).focused);
    assert_eq!(background(&app, locked), focus, "spawned with the cursor: the highlight is drawn");

    // The cursor leaves and comes back, in place (the restyle, no respawn).
    app.world_mut().get_mut::<MenuVisualState>(locked).unwrap().focused = false;
    app.update();
    assert_eq!(background(&app, locked), grey, "the cursor left: grey again");
    app.world_mut().get_mut::<MenuVisualState>(locked).unwrap().focused = true;
    app.update();
    assert_eq!(background(&app, locked), focus, "the cursor came back: the highlight is drawn");
}

#[test]
fn equal_row_keys_in_two_menus_keep_independent_press_arms() {
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    let first = menu_id(app.world());
    let second = app
        .world_mut()
        .spawn(crate::MenuInteraction::<Action>::default())
        .id();
    let rows = [first, second].map(|menu| {
        app.world_mut()
            .spawn((
                Button,
                AmbitionMenuControlKind(MenuControlKind::Action),
                crate::MenuSurface(menu),
                AmbitionMenuControl {
                    kind: MenuControlKind::Action,
                    action: Some(Action::Equip),
                    focus: MenuFocusKey::default(),
                },
            ))
            .id()
    });
    for (index, row) in rows.iter().enumerate() {
        press_with(&mut app, *row, bevy::picking::pointer::PointerId::Touch(index as u64));
    }
    assert!(app
        .world_mut()
        .resource_mut::<Messages<crate::MenuActionActivated<Action>>>()
        .drain()
        .next()
        .is_none());
    for (index, row) in rows.into_iter().enumerate() {
        release_with(&mut app, row, bevy::picking::pointer::PointerId::Touch(index as u64));
        let emitted: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<crate::MenuActionActivated<Action>>>()
            .drain()
            .collect();
        assert_eq!(
            emitted,
            vec![crate::MenuActionActivated {
                menu: [first, second][index],
                action: Action::Equip
            }]
        );
    }
}

#[test]
fn a_destructive_confirmation_in_one_menu_cannot_confirm_another_menu() {
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    app.insert_resource(crate::MenuDestructiveActions::<Action>::new(|_| true));
    let first = menu_id(app.world());
    let second = app
        .world_mut()
        .spawn(crate::MenuInteraction::<Action>::default())
        .id();
    let rows = [first, second].map(|menu| {
        app.world_mut()
            .spawn((
                Button,
                AmbitionMenuControlKind(MenuControlKind::Action),
                crate::MenuSurface(menu),
                AmbitionMenuControl {
                    kind: MenuControlKind::Action,
                    action: Some(Action::Equip),
                    focus: MenuFocusKey::default(),
                },
            ))
            .id()
    });
    for (index, should_confirm) in [(0, false), (1, false), (0, true), (1, true)] {
        press(&mut app, rows[index]);
        release(&mut app, rows[index]);
        let emitted: Vec<_> = app
            .world_mut()
            .resource_mut::<Messages<crate::MenuActionActivated<Action>>>()
            .drain()
            .collect();
        let expected = if should_confirm {
            vec![crate::MenuActionActivated {
                menu: [first, second][index],
                action: Action::Equip,
            }]
        } else {
            vec![]
        };
        assert_eq!(emitted, expected);

    }
}

#[test]
fn motion_and_release_follow_the_finger_that_armed_each_menu() {
    use bevy::picking::pointer::{PointerAction, PointerButton, PointerId, PointerInput};
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    let menus = [menu_id(app.world()), app.world_mut().spawn(crate::MenuInteraction::<Action>::default()).id()];
    let rows = menus.map(|menu| app.world_mut().spawn((
        crate::MenuSurface(menu),
        Button,
                AmbitionMenuControlKind(MenuControlKind::Action),
        AmbitionMenuControl { kind: MenuControlKind::Action, action: Some(Action::Equip), focus: MenuFocusKey::default() },
    )).id());
    press_with(&mut app, rows[0], PointerId::Touch(1));
    press_with(&mut app, rows[1], PointerId::Touch(2));
    let mut far = pointer_location();
    far.position = Vec2::splat(100.0);
    for id in [PointerId::Touch(99), PointerId::Touch(1)] {
        app.world_mut().write_message(PointerInput::new(id, far.clone(), PointerAction::Move { delta: Vec2::splat(100.0) }));
    }
    app.update();
    // A round trip outside all widgets still cancels the first finger's tap.
    release_with(&mut app, rows[0], PointerId::Touch(1));
    assert!(drain_activations(&mut app).is_empty());
    release_with(&mut app, rows[1], PointerId::Touch(2));
    assert_eq!(drain_activations(&mut app), vec![crate::MenuActionActivated { menu: menus[1], action: Action::Equip }]);

    press_with(&mut app, rows[0], PointerId::Touch(1));
    // A release over empty space produces no control event.
    app.world_mut().write_message(PointerInput::new(PointerId::Touch(1), pointer_location(), PointerAction::Release(PointerButton::Primary)));
    app.update();
    release_with(&mut app, rows[0], PointerId::Touch(1));
    assert!(drain_activations(&mut app).is_empty(), "an old arm cannot activate on a later release");
}

#[test]
fn two_taps_in_one_frame_keep_their_event_order() {
    use bevy::picking::{backend::HitData, events::{Press, Release}, pointer::{PointerButton, PointerId}};
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    spawn_view(&mut app, 0, None);
    let rows = [equip_row(&mut app), setting_row(&mut app)];
    for row in rows {
        app.world_mut().trigger(Pointer::new(PointerId::Mouse, pointer_location(), Press {
            button: PointerButton::Primary, hit: HitData::new(row, 0.0, None, None), count: 1,
        }, row));
        app.world_mut().trigger(Pointer::new(PointerId::Mouse, pointer_location(), Release {
            button: PointerButton::Primary, hit: HitData::new(row, 0.0, None, None),
        }, row));
    }
    let menu = menu_id(app.world());
    assert_eq!(drain_activations(&mut app), vec![
        crate::MenuActionActivated { menu, action: Action::Equip },
        crate::MenuActionActivated { menu, action: Action::Setting },
    ]);
}

#[test]
fn tab_gestures_follow_their_own_pointer_across_menus() {
    use bevy::picking::pointer::{PointerAction, PointerId, PointerInput};
    let mut app = build_app();
    install_bevy_ui_menu_tabs(&mut app);
    let menus = [menu_id(app.world()), app.world_mut().spawn(crate::MenuInteraction::<Action>::default()).id()];
    let rows = menus.map(|menu| app.world_mut().spawn((
        crate::MenuSurface(menu),
        BevyUiMenuTab { index: 2, active: false, focused: false },
    )).id());
    press_with(&mut app, rows[0], PointerId::Touch(1));
    press_with(&mut app, rows[1], PointerId::Touch(2));
    release_with(&mut app, rows[0], PointerId::Touch(99));
    assert!(app.world_mut().resource_mut::<Messages<crate::MenuTabActivated>>().drain().next().is_none());
    release_with(&mut app, rows[1], PointerId::Touch(2));
    assert_eq!(app.world_mut().resource_mut::<Messages<crate::MenuTabActivated>>().drain().collect::<Vec<_>>(),
        vec![crate::MenuTabActivated { menu: menus[1], index: 2 }]);
    let mut far = pointer_location();
    far.position = Vec2::splat(100.0);
    app.world_mut().write_message(PointerInput::new(PointerId::Touch(1), far, PointerAction::Move { delta: Vec2::splat(100.0) }));
    app.update();
    release_with(&mut app, rows[0], PointerId::Touch(1));
    assert!(app.world_mut().resource_mut::<Messages<crate::MenuTabActivated>>().drain().next().is_none());
}

#[test]
fn a_raw_release_uses_the_pressed_bounds_after_a_widget_rebuild() {
    use bevy::picking::pointer::{PointerAction, PointerButton, PointerId, PointerInput};
    for (release_x, rebuild, expected) in [(0.0, true, 1), (11.0, true, 0), (0.0, false, 0)] {
        let mut app = build_app();
        install_bevy_ui_menu_actions::<Action>(&mut app);
        spawn_view(&mut app, 0, None);
        let row = equip_row(&mut app);
        press(&mut app, row);
        let menu = menu_id(app.world());
        app.world_mut().get_mut::<crate::MenuInteraction<Action>>(menu).unwrap().bounds = Some(crate::PointerTapBounds {
            rect: Rect::from_center_size(Vec2::ZERO, Vec2::splat(20.0)),
            target: pointer_location().target,
        });
        let roots: Vec<_> = app.world_mut().query_filtered::<Entity, With<BevyUiMenuRoot>>().iter(app.world()).collect();
        for root in roots { app.world_mut().despawn(root); }
        for _ in 0..3 { app.update(); }
        if rebuild { spawn_view(&mut app, 0, None); }
        let mut location = pointer_location();
        location.position.x = release_x;
        app.world_mut().write_message(PointerInput::new(PointerId::Mouse, location, PointerAction::Release(PointerButton::Primary)));
        app.update();
        assert_eq!(drain_activations(&mut app).len(), expected);
        assert!(!app.world().get::<crate::MenuInteraction<Action>>(menu).unwrap().arm.is_armed());
    }
}

#[test]
fn changing_a_controls_action_cancels_its_old_press() {
    let mut app = build_app();
    install_bevy_ui_menu_actions::<Action>(&mut app);
    spawn_view(&mut app, 0, None);
    let row = equip_row(&mut app);
    press(&mut app, row);
    app.world_mut().get_mut::<AmbitionMenuControl<Action>>(row).unwrap().action = Some(Action::Setting);
    release(&mut app, row);
    assert!(drain_activations(&mut app).is_empty());
}

/// The left step zone of a value row starts at the row's own corner.
#[test]
fn a_step_zone_does_not_take_the_cursor_of_its_row() {
    let row = MenuRect::new(16.0, 20.0, 68.0, 8.0);
    let zone = MenuRect::new(16.0, 20.0, 11.0, 8.0);
    let mut page = MenuPageModel::new(Page::Inventory, "System", MenuColor::BLACK);
    page.control(row, MenuControlKind::OptionToggle, "Volume", None, false, false, Some(Action::Setting));
    page.control(zone, MenuControlKind::OptionChoice, "<", None, false, false, Some(Action::Equip));
    let mut app = build_app();
    app.world_mut().commands().queue(move |world: &mut World| {
        let view = BevyUiMenuView {
            menu: menu_id(world),
            tabs: &tab_set(),
            active_tab: 0,
            page: &page,
            surface: Vec2::new(1280.0, 720.0),
            focused: Some(MenuFocusKey::of(MenuControlKind::OptionToggle, row)),
            focused_tab: None,
            theme: Default::default(),
        };
        spawn_bevy_ui_menu(&mut world.commands(), &view);
    });
    app.update();
    let focused: Vec<_> = app
        .world_mut()
        .query_filtered::<&AmbitionMenuControl<Action>, With<BevyUiMenuFocused>>()
        .iter(app.world())
        .map(|control| control.kind)
        .collect();
    assert_eq!(focused, [MenuControlKind::OptionToggle]);
}

/// Another theme draws the whole tree again, and a hover keeps its colours.
#[test]
fn a_menu_has_the_colours_of_its_theme() {
    let mut app = tab_app();
    let paper = UiTheme::engine("engine.paper").unwrap();
    let old = tab_entity(&mut app, 1);
    let (page, _) = sample_page();
    let tabs = tab_set();
    app.world_mut().commands().queue(move |world: &mut World| {
        let view = BevyUiMenuView {
            menu: menu_id(world),
            tabs: &tabs,
            active_tab: 1,
            page: &page,
            surface: Vec2::new(1280.0, 720.0),
            focused: None,
            focused_tab: Some(2),
            theme: paper,
        };
        let mut commands = world.commands();
        spawn_bevy_ui_menu(&mut commands, &view);
    });
    app.world_mut().entity_mut(old).despawn();
    app.update();
    let open = tab_entity(&mut app, 1);
    assert_eq!(background(&app, open), ink(paper.colors.cursor));
    set_interaction(&mut app, open, PickingInteraction::Hovered);
    assert_eq!(background(&app, open), hover_lift(ink(paper.colors.cursor), true));
}
