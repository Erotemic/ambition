//! Flat `bevy_ui` renderer for [`MenuPageModel`].
//!
//! This module owns model-to-entity presentation only. It spawns tabs,
//! panels, labels, focusable controls, grids, and scrollbars, and tags
//! interactive entities with [`AmbitionMenuControl`] and focus/selection
//! state. Hosts do navigation and action dispatch separately. The renderer is
//! generic over page/action ids and shares the backend-agnostic model with
//! other menu presentations.

use crate::ui_theme::{UiColors, UiTheme};
use bevy::ecs::relationship::RelatedSpawnerCommands;
use bevy::prelude::*;
use bevy::picking::hover::PickingInteraction;
use bevy::ui::UiGlobalTransform;

use crate::{
    scrollbar_fraction_from_rect, scrollbar_thumb_layout, AmbitionMenuControl, AmbitionMenuRoot,
    MenuColor, MenuControlKind, MenuNode, MenuPageModel, MenuRect, MenuTextAlign, MenuVisualState,
    ScrollThumb,
};

/// Root marker for a spawned flat `bevy_ui` menu tree.
///
/// Despawn this entity to tear the menu down; respawn via [`spawn_bevy_ui_menu`]
/// when the view changes.
#[derive(Component, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BevyUiMenuRoot;

#[derive(Component, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BevyUiMenuPanel;

/// Marker for the tab-bar row container.
#[derive(Component, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BevyUiMenuTabBar;

/// Marker for the active page's body container.
#[derive(Component, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BevyUiMenuBody;

/// One tab button in the tab bar.
///
/// `index` is the tab's position in the ordered tab set. `active` mirrors the
/// view's active tab, so a host can map a clicked tab to its index directly.
#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
pub struct BevyUiMenuTab {
    pub index: usize,
    pub active: bool,
    /// Keyboard focus is on this tab (the tab bar has focus and the cursor is
    /// on it). Drawn with a focus ring distinct from the active highlight.
    pub focused: bool,
}

/// Flag on the single focused control entity (the cursor).
///
/// The focused control also carries `MenuVisualState { focused: true, .. }`.
/// This marker lets the host find the cursor entity directly.
#[derive(Component, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BevyUiMenuFocused;

/// Marker for the scrollbar track entity (a `MenuControlKind::Scrollbar` node).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct BevyUiMenuScrollbar {
    /// The thumb geometry the host computed (track fractions in `0..=1`).
    pub thumb: ScrollThumb,
}

/// Marker for the scrollbar thumb child (the grab handle / position indicator).
#[derive(Component, Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BevyUiMenuScrollbarThumb;

/// Scheduling seam for flat Bevy-UI pointer/touch activation.
///
/// Hosts consume [`crate::MenuActionActivated`] / [`crate::MenuTabActivated`]
/// after this set, then route them through the same semantic command/dispatch
/// paths used by keyboard and controller input.
#[derive(SystemSet, Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct BevyUiMenuInteractionSet;

/// A single tab descriptor: its stable page id + the label drawn on the button.
#[derive(Clone, Debug, PartialEq)]
pub struct BevyUiMenuTabSpec<PageId> {
    pub id: PageId,
    pub label: String,
}

impl<PageId> BevyUiMenuTabSpec<PageId> {
    pub fn new(id: PageId, label: impl Into<String>) -> Self {
        Self {
            id,
            label: label.into(),
        }
    }
}

/// Everything the renderer needs to draw one frame of the flat menu.
///
/// This is the renderer's single input, built by the host: the ordered tab
/// set, the active tab, the active page's [`MenuPageModel`], and the focused
/// control key. The renderer is a pure function of this view; it only spawns
/// the entity tree.
pub struct BevyUiMenuView<'a, PageId, Action> {
    /// The stable menu entity that owns this view.
    pub menu: Entity,
    /// The ordered tab set (page id + label), drawn left→right in the tab bar.
    pub tabs: &'a [BevyUiMenuTabSpec<PageId>],
    /// Index into `tabs` of the active tab (clamped on use).
    pub active_tab: usize,
    /// The active page's model: the body the renderer draws.
    pub page: &'a MenuPageModel<PageId, Action>,
    /// The size of the menu's area in logical pixels, from which each text
    /// gets its first size. A menu that covers the window reads it from
    /// [`MenuWindow`]; a menu with a part of the window gives that part.
    pub surface: Vec2,
    /// The focused control's focus key (cursor), if any control is focused.
    ///
    /// A control whose [`MenuFocusKey`](crate::MenuFocusKey) equals this is
    /// drawn focused and flagged with [`BevyUiMenuFocused`].
    pub focused: Option<crate::MenuFocusKey>,
    /// When keyboard focus is on the tab bar, the index of the tab under the
    /// cursor, drawn with a focus ring. `None` means focus is in the body; the
    /// active tab is still highlighted via [`BevyUiMenuTab::active`].
    pub focused_tab: Option<usize>,
    /// The colours: [`MenuWindow::theme`].
    pub theme: UiTheme,
}

/// The surface of a menu that covers the display.
#[derive(bevy::ecs::system::SystemParam)]
pub struct MenuWindow<'w, 's> {
    windows: Query<'w, 's, &'static Window, With<bevy::window::PrimaryWindow>>,
    cameras: Query<'w, 's, &'static Camera, With<IsDefaultUiCamera>>,
    themes: crate::ui_theme::UiThemes<'w, 's>,
    parts: ambition_platformer2d_world::game_look::EngineParts<'w, 's>,
}

impl MenuWindow<'_, '_> {
    /// The window in logical pixels, or the UI camera's target in an app that
    /// draws to an image. An app with neither has 1280x720.
    pub fn surface(&self) -> Vec2 {
        self.windows.single().ok().map(Window::size)
            .or_else(|| self.cameras.iter().find_map(Camera::logical_target_size))
            .unwrap_or(Vec2::new(1280.0, 720.0))
    }

    /// Whether the engine draws the pause menu over the live room.
    pub fn draws_pause(&self) -> bool {
        self.parts.draws_here(ambition_platformer2d_world::game_look::EnginePart::Pause)
    }

    /// The theme of a menu over the live room.
    pub fn theme(&self) -> UiTheme {
        self.themes.here()
    }

    /// The theme of the program's own screens: a title, a launcher.
    pub fn host_theme(&self) -> UiTheme {
        self.themes.host()
    }
}

/// The theme that a control or a tab was drawn with, for its restyle.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct MenuTheme(pub UiTheme);

fn ink([r, g, b, a]: crate::ui_theme::Ink) -> Color {
    Color::srgba(r, g, b, a)
}

/// Convert a renderer-neutral [`MenuColor`] into a Bevy [`Color`].
fn to_color(c: MenuColor) -> Color {
    Color::srgba(c.r, c.g, c.b, c.a)
}

/// Bevy text justification for a [`MenuTextAlign`].
fn to_justify(align: MenuTextAlign) -> Justify {
    match align {
        MenuTextAlign::Left => Justify::Left,
        MenuTextAlign::Center => Justify::Center,
        MenuTextAlign::Right => Justify::Right,
    }
}

/// Absolutely-positioned [`Node`] from a normalized page rect (percent space).
fn node_from_rect(rect: MenuRect) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: Val::Percent(rect.x),
        top: Val::Percent(rect.y),
        width: Val::Percent(rect.w),
        height: Val::Percent(rect.h),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    }
}

/// How much a pointer hover lightens a fill (Q70).
///
/// Hover is the third menu state, after selected (the active value) and
/// focused (the keyboard/controller cursor). It changes the fill that the
/// other two states chose. It does not replace that fill, so a hovered gold
/// cursor stays gold and a hovered teal selection stays teal. It never uses
/// the focus color, so the pointer cannot look like the cursor.
const HOVER_LIFT: f32 = 0.10;

/// The shared hover rule for tabs and controls: lighten `base`.
fn hover_lift(base: Color, hovered: bool) -> Color {
    if !hovered {
        return base;
    }
    let c = base.to_srgba();
    Color::srgba(
        (c.red + HOVER_LIFT).min(1.0),
        (c.green + HOVER_LIFT).min(1.0),
        (c.blue + HOVER_LIFT).min(1.0),
        c.alpha,
    )
}

/// Background tint for a control. A hover lightens the fill (see
/// [`hover_lift`]).
fn control_bg(
    colors: &UiColors,
    kind: MenuControlKind,
    focused: bool,
    selected: bool,
    hovered: bool,
    important: bool,
) -> Color {
    if matches!(kind, MenuControlKind::Scrollbar) {
        return ink(colors.scroll_track);
    }
    hover_lift(control_rest_bg(colors, focused, selected, important), hovered)
}

/// A control's fill before hover.
fn control_rest_bg(colors: &UiColors, focused: bool, selected: bool, important: bool) -> Color {
    // Focused (keyboard/controller cursor) and selected (equipped/active
    // setting) must look different; both together are brightest. The cube
    // shows the cursor with a separate focus ring; the flat backend folds it
    // into the background.
    ink(match (focused, selected) {
        (true, true) => colors.cursor_bright,
        (true, false) => colors.cursor,
        (false, true) => colors.row_chosen,
        (false, false) if important => colors.row_important,
        (false, false) => colors.row,
    })
}

/// The width of the focus ring of a tab under the keyboard/controller cursor.
const TAB_FOCUS_RING_PX: f32 = 3.0;

/// A tab's fill: the cursor's when it is the active tab, and lightened by a pointer hover (see [`hover_lift`]). Keyboard focus is the
/// border ring, not the fill, so focus and hover can show at the same time.
fn tab_bg(colors: &UiColors, active: bool, hovered: bool) -> Color {
    hover_lift(ink(if active { colors.cursor } else { colors.tab }), hovered)
}

fn tab_text(colors: &UiColors, active: bool) -> Color {
    ink(if active { colors.text_on_cursor } else { colors.text })
}

/// The ring always has its width, so the tab's text box does not change when
/// the cursor comes.
fn tab_ring(colors: &UiColors, focused: bool) -> BorderColor {
    BorderColor::all(if focused { ink(colors.cursor_bright) } else { Color::NONE })
}

/// The pointer is over a control or tab. `Pressed` also means "under the
/// pointer".
fn pointer_over(interaction: PickingInteraction) -> bool {
    interaction != PickingInteraction::None
}

/// The font source for all menu surfaces.
///
/// A [`FontSource`](bevy::text::FontSource) is a family (or generic
/// category); the weight is on the `TextFont`, so a menu can choose a weight
/// within the host's typeface. The menu crate owns no path, file, or family
/// name: the host resolves it through `ambition_render::ui_fonts::UiFonts`.
/// `None` means nothing was resolved and Bevy's built-in font is used.
#[derive(bevy::prelude::Resource, Default, Clone, Debug)]
pub struct MenuFont(pub Option<bevy::text::FontSource>);

const PANEL_WIDTH: f32 = 64.0;
const PANEL_HEIGHT: f32 = 74.0;
const TAB_HEIGHT: f32 = 44.0;

/// Get the page size in logical pixels for a menu surface.
pub fn menu_page_size(surface_size: Vec2) -> Vec2 {
    (surface_size * Vec2::new(PANEL_WIDTH, PANEL_HEIGHT) * 0.01
        - Vec2::new(0.0, TAB_HEIGHT)).max(Vec2::ONE)
}

/// Spawn the flat tabbed menu under a fresh [`BevyUiMenuRoot`] and return its
/// entity.
///
/// The panel is a centered window about the size of the kaleidoscope cube,
/// not a full-screen layout. The body draws page nodes by absolute percent
/// rect (percent of the panel), matching the model's layout. The tab bar uses
/// flex so tabs share the panel width.
pub fn spawn_bevy_ui_menu<PageId, Action>(
    commands: &mut Commands,
    view: &BevyUiMenuView<PageId, Action>,
) -> Entity
where
    PageId: Clone + Send + Sync + 'static,
    Action: Clone + Send + Sync + 'static,
{
    spawn_bevy_ui_menu_with_assets(commands, view, None)
}

/// Like [`spawn_bevy_ui_menu`], with an optional [`AssetServer`] so item cells
/// can draw their icon image. With `None` (for example a headless test with
/// no `AssetPlugin`), icons fall back to the label. The host always passes
/// one, so the Items tab shows the same icons as the cube.
pub fn spawn_bevy_ui_menu_with_assets<PageId, Action>(
    commands: &mut Commands,
    view: &BevyUiMenuView<PageId, Action>,
    assets: Option<&AssetServer>,
) -> Entity
where
    PageId: Clone + Send + Sync + 'static,
    Action: Clone + Send + Sync + 'static,
{
    spawn_bevy_ui_menu_with_font(commands, view, assets, None)
}

/// [`spawn_bevy_ui_menu_with_assets`], plus the font the host wants menus drawn
/// in. See [`MenuFont`].
pub fn spawn_bevy_ui_menu_with_font<PageId, Action>(
    commands: &mut Commands,
    view: &BevyUiMenuView<PageId, Action>,
    assets: Option<&AssetServer>,
    font: Option<&bevy::text::FontSource>,
) -> Entity
where
    PageId: Clone + Send + Sync + 'static,
    Action: Clone + Send + Sync + 'static,
{
    let active_tab = view.active_tab.min(view.tabs.len().saturating_sub(1));
    let colors = &view.theme.colors;
    // Full-screen scrim: centers the panel and dims/blocks the world behind it.
    let root = commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(ink(colors.backdrop)),
            // On top of the gameplay HUD so the menu's buttons get the pointer.
            GlobalZIndex(1000),
            BevyUiMenuRoot,
            crate::MenuSurface(view.menu),
            super::MenuPresentationOf(view.menu),
            AmbitionMenuRoot,
            Name::new("bevy_ui menu root"),
        ))
        .id();

    commands.entity(root).with_children(|root| {
        root.spawn((
            Node {
                width: Val::Percent(PANEL_WIDTH),
                height: Val::Percent(PANEL_HEIGHT),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            // The model's `page.background` is
            // near-transparent for the cube's opaque face, so the flat renderer
            // supplies this backing.
            BackgroundColor(ink(colors.panel)),
            BevyUiMenuPanel,
            Name::new("menu panel"),
        ))
        .with_children(|panel| {
            let mut tabs = Vec::with_capacity(view.tabs.len());
            // --- Tab bar ---------------------------------------------------------
            panel
                .spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(TAB_HEIGHT),
                        flex_direction: FlexDirection::Row,
                        ..default()
                    },
                    BevyUiMenuTabBar,
                    Name::new("menu tab bar"),
                ))
                .with_children(|bar| {
                    for (i, tab) in view.tabs.iter().enumerate() {
                        let state = BevyUiMenuTab {
                            index: i,
                            active: i == active_tab,
                            focused: view.focused_tab == Some(i),
                        };
                        let fit = text::MenuTextFit::caption(
                            &tab.label, TAB_HEIGHT - 2.0 * TAB_FOCUS_RING_PX, view.surface,
                        );
                        let entity = bar.spawn((
                            Button,
                            PickingInteraction::None,
                            Node {
                                flex_grow: 1.0,
                                flex_basis: Val::Px(0.0),
                                min_width: Val::Px(0.0),
                                height: Val::Percent(100.0),
                                justify_content: JustifyContent::Center,
                                align_items: AlignItems::Center,
                                border: UiRect::all(Val::Px(TAB_FOCUS_RING_PX)),
                                ..default()
                            },
                            // A tab spawns unhovered; `restyle_bevy_ui_menu_tabs`
                            // follows the pointer and the cursor in place.
                            BackgroundColor(tab_bg(colors, state.active, false)),
                            tab_ring(colors, state.focused),
                            MenuTheme(view.theme),
                            crate::MenuSurface(view.menu),
                            state,
                            Name::new(format!("tab[{i}]")),
                        ))
                        .with_children(|btn| {
                            btn.spawn((
                                Text::new(tab.label.clone()),
                                Node { max_width: Val::Percent(100.0), min_width: Val::Px(0.0), ..default() },
                                TextLayout::new(Justify::Center, bevy::text::LineBreak::NoWrap),
                                fit,
                                Pickable::IGNORE,
                                // Tab labels are game-authored strings (see the
                                // row-label note in `spawn.rs`). A `Text`
                                // without `TextFont` gets the default one,
                                // which is the ASCII subset.
                                fit.text_font(font),
                                TextColor(tab_text(colors, state.active)),
                            ));
                        })
                        .id();
                        tabs.push((entity, tab.label.clone()));
                    }
                });

            // --- Active page body -----------------------------------------------
            let mut body = panel.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        flex_grow: 1.0,
                        position_type: PositionType::Relative,
                        ..default()
                    },
                    // Not tagged `AmbitionMenuPage`: that is the cube's face
                    // marker, and `rebuild_cube_faces` despawns every
                    // `AmbitionMenuPage` when `ActiveMenuPages` changes, which
                    // would empty this panel.
                    BevyUiMenuBody,
                    Name::new("menu body"),
                ));
            let mut nodes = Vec::with_capacity(view.page.nodes.len());
            body.with_children(|body| {
                for (index, node) in view.page.nodes.iter().enumerate() {
                    let sheet = view.page.sheet_of(index);
                    let entity = spawn_node(body, view.menu, view.surface, node, sheet, view.focused, assets, font, &view.theme);
                    nodes.push(entity.map(|entity| (entity, node.clone(), sheet)));
                }
            });
            body.insert(body::RenderedBody { nodes, tabs, font: font.cloned(), theme: view.theme });
        });
    });

    root
}

// Draw-order layers that mirror the cube's depth bands. Without them, bevy_ui
// sibling order paints a later background panel over earlier text. A per-node
// `ZIndex` gives back-to-front order: panels, then controls, then text.
/// The maximum size of control and tab labels, as a percent
/// of viewport height: 20 px on a 720 px viewport.
///
/// A control's box is a percent of the viewport ([`crate::MenuRect`]). Text in
/// pixels did not follow it: on a 360 px viewport a row was half as tall, its
/// label was not, and each description ran into the row below (the launcher,
/// measured 2026-10-09).
pub(crate) const CONTROL_TEXT_VH: f32 = 20.0 / 7.2;

const LAYER_CONTROL: i32 = 10_000;
const LAYER_TEXT: i32 = 20_000;
/// More than the layers of one sheet, so a cover is in front of all of them.
const LAYERS_OF_A_SHEET: i32 = 30_000;

/// The scrollbar track's screen rect `(top_y, height)` in logical pixels,
/// from its `bevy_ui` layout. Scaled by `inverse_scale_factor` to match the
/// pointer location, which picking reports in logical pixels. The flat
/// counterpart of the kaleidoscope cube's `scrollbar_fraction`.
fn bevy_ui_track_rect(computed: &ComputedNode, transform: &UiGlobalTransform) -> (f32, f32) {
    let inv = computed.inverse_scale_factor();
    let height = computed.size().y * inv;
    let center_y = transform.translation.y * inv;
    (center_y - height * 0.5, height)
}

fn bevy_ui_scrollbar_fraction(
    computed: &ComputedNode,
    transform: &UiGlobalTransform,
    pointer_y: f32,
) -> Option<f32> {
    let (top_y, height) = bevy_ui_track_rect(computed, transform);
    scrollbar_fraction_from_rect(top_y, height, pointer_y)
}

/// A press on the scrollbar marks the track held by that pointer (so
/// [`bevy_ui_scrollbar_press_drag`] tracks it) and jumps the scroll to the
/// pressed position. Mirrors the cube's `scrollbar_press`.
fn bevy_ui_scrollbar_press(
    press: On<Pointer<Press>>,
    bars: Query<&crate::MenuSurface, With<BevyUiMenuScrollbar>>,
    mut states: Query<&mut crate::ScrollbarDragState>,
    mut out: MessageWriter<crate::MenuScrollDragged>,
) {
    let Ok(surface) = bars.get(press.entity) else {
        return;
    };
    let Ok(mut drag) = states.get_mut(surface.0) else {
        return;
    };
    drag.pressed_by = Some(press.pointer_id);
    if let Some(fraction) = crate::scrollbar_fraction_from_rect(
        drag.track_top_y,
        drag.track_height,
        press.pointer_location.position.y,
    ) {
        out.write(crate::MenuScrollDragged {
            menu: surface.0,
            fraction,
        });
    }
}

/// Keep each menu's last valid track geometry across widget rebuilds.
fn bevy_ui_maintain_track_rect(
    bars: Query<
        (&ComputedNode, &UiGlobalTransform, &crate::MenuSurface),
        With<BevyUiMenuScrollbar>,
    >,
    mut states: Query<&mut crate::ScrollbarDragState>,
) {
    for (computed, transform, surface) in &bars {
        let (top_y, height) = bevy_ui_track_rect(computed, transform);
        if height > f32::EPSILON {
            if let Ok(mut drag) = states.get_mut(surface.0) {
                drag.track_top_y = top_y;
                drag.track_height = height;
            }
        }
    }
}

fn bevy_ui_scrollbar_drag(
    drag: On<Pointer<Drag>>,
    bars: Query<
        (&ComputedNode, &UiGlobalTransform, &crate::MenuSurface),
        With<BevyUiMenuScrollbar>,
    >,
    mut out: MessageWriter<crate::MenuScrollDragged>,
) {
    if let Ok((computed, transform, surface)) = bars.get(drag.entity) {
        if let Some(fraction) =
            bevy_ui_scrollbar_fraction(computed, transform, drag.pointer_location.position.y)
        {
            out.write(crate::MenuScrollDragged {
                menu: surface.0,
                fraction,
            });
        }
    }
}

/// Publish hover as a preview, distinct from activation. Only the first hovered
/// row is emitted; overlapping pickable rows are treated as a layout error rather
/// than exposing query order to the host.
fn publish_bevy_ui_menu_previews<Action>(
    rows: Query<
        (
            &PickingInteraction,
            &AmbitionMenuControl<Action>,
            &crate::MenuSurface,
        ),
        With<Button>,
    >,
    mut menus: Query<(Entity, &mut crate::MenuInteraction<Action>)>,
    mut previewed: MessageWriter<crate::MenuActionPreviewed<Action>>,
) where
    Action: Clone + PartialEq + Send + Sync + 'static,
{
    for (menu, mut state) in &mut menus {
        let last = &mut state.preview;
        let hovered = rows
            .iter()
            .find(|(interaction, _, surface)| {
                surface.0 == menu && **interaction == PickingInteraction::Hovered
            })
            .and_then(|(_, control, _)| control.action.clone());

        // Edge-triggered: a pointer resting on a row stays `Hovered`, and a
        // message per frame would force the host to debounce. Compared by action
        // value, not its `Debug` text.
        if hovered == *last {
            continue;
        }
        *last = hovered.clone();
        if let Some(action) = hovered {
            previewed.write(crate::MenuActionPreviewed { menu, action });
        }
    }
}

/// The things the flat menu's systems read: its controls (a menu tree's, and
/// lone ones such as the shell's startup card) and its tabs.
type FlatMenuParts = Or<(With<crate::AnyMenuControl>, With<BevyUiMenuTab>)>;

/// True while a menu control or tab exists, and on the first frame after the
/// last one goes: that frame lets the edge-triggered readers see no controls
/// and forget the last hover, so a menu reopened under a resting pointer
/// previews its row again.
pub fn a_flat_menu_is_up_or_was() -> impl FnMut(Query<(), FlatMenuParts>) -> bool + Clone {
    let mut was_up = false;
    move |parts: Query<(), FlatMenuParts>| {
        let up = !parts.is_empty();
        let run = up || was_up;
        was_up = up;
        run
    }
}

/// Install pointer/touch activation for one host action type.
///
/// Call once for every concrete `Action` rendered through
/// [`spawn_bevy_ui_menu_with_assets`]. Different menu producers may coexist in
/// one App because each monomorphized [`AmbitionMenuControl<Action>`] is a
/// distinct ECS component type.
pub fn install_bevy_ui_menu_actions<Action>(app: &mut App)
where
    Action: Clone + PartialEq + Send + Sync + 'static,
{
    install_bevy_ui_menu_restyle(app);
    pointer::install_messages(app);
    app.add_observer(pointer::press_actions::<Action>)
        .add_observer(pointer::release_actions::<Action>)
        .add_message::<crate::MenuActionActivated<Action>>()
        .add_message::<crate::MenuActionPreviewed<Action>>();
    // A menu can go while a pointer is down on it, and the release still counts.
    let mut a_control_is_up = bevy_system_sleep::any::<With<AmbitionMenuControl<Action>>>();
    let mut a_pointer_is_held = bevy_system_sleep::any_where::<&crate::MenuInteraction<Action>>(|menu| menu.holds_a_pointer());
    let in_use = move |world: &World| a_control_is_up(world) || a_pointer_is_held(world);
    bevy_system_sleep::sleep_until(app, &[], in_use, |app| {
        app.add_systems(PreUpdate, pointer::track_action_motion::<Action>
            .after(bevy::picking::PickingSystems::ProcessInput)
            .before(bevy::picking::events::pointer_events))
            .add_systems(Update, pointer::finish_actions::<Action>.before(BevyUiMenuInteractionSet))
            .add_systems(
                Update,
                publish_bevy_ui_menu_previews::<Action>.in_set(BevyUiMenuInteractionSet),
            );
    });
}

/// Copy pointer hover into [`MenuVisualState::hovered`].
///
/// This system is the only writer of `hovered` on flat controls. Hosts write
/// `focused` and `selected`; a hover never changes them (Q70). Filtered on
/// `Changed<PickingInteraction>` and written only on a real change, so a resting
/// pointer costs nothing and the restyle below runs once per edge.
pub fn sync_bevy_ui_menu_hover(
    mut controls: Query<
        (&PickingInteraction, &mut MenuVisualState),
        (Changed<PickingInteraction>, With<AmbitionMenuControlKind>),
    >,
) {
    for (interaction, mut state) in &mut controls {
        let hovered = pointer_over(*interaction);
        if state.hovered != hovered {
            state.hovered = hovered;
        }
    }
}

/// Recolor a tab in place when the pointer, the cursor or the active page
/// changes. Same hover rule as the controls.
fn restyle_bevy_ui_menu_tabs(
    mut tabs: Query<
        (&BevyUiMenuTab, &MenuTheme, &PickingInteraction, &Children, &mut BackgroundColor, &mut BorderColor),
        Or<(Changed<PickingInteraction>, Changed<BevyUiMenuTab>)>,
    >,
    mut texts: Query<&mut TextColor>,
) {
    for (tab, MenuTheme(theme), interaction, children, mut background, mut border) in &mut tabs {
        background.set_if_neq(BackgroundColor(tab_bg(&theme.colors, tab.active, pointer_over(*interaction))));
        border.set_if_neq(tab_ring(&theme.colors, tab.focused));
        let mut labels = texts.iter_many_mut(children);
        while let Some(mut color) = labels.fetch_next() {
            color.set_if_neq(TextColor(tab_text(&theme.colors, tab.active)));
        }
    }
}

/// Recolor a control when its runtime state changes, without respawning it.
///
/// [`MenuVisualState`] carries everything [`spawn::control_look`] needs,
/// including the authored `important`, so a restyle never reads page data.
/// Filtered on `Changed<MenuVisualState>`, so a quiet menu costs one empty
/// query. Any `&mut` deref marks a change, so hosts should write only on change.
fn restyle_bevy_ui_menu_controls(
    mut controls: Query<
        (
            Entity,
            &MenuVisualState,
            &mut BackgroundColor,
            &AmbitionMenuControlKind,
            Option<&MenuTheme>,
        ),
        Changed<MenuVisualState>,
    >,
    children: Query<&Children>,
    mut texts: Query<&mut TextColor>,
    mut icons: Query<&mut ImageNode, With<text::MenuIcon>>,
) {
    for (entity, state, mut background, kind, theme) in &mut controls {
        let theme = theme.copied().unwrap_or_default().0;
        let look = spawn::control_look(&theme.colors, kind.0, state);
        for child in children.iter_descendants(entity) {
            if let Ok(mut color) = texts.get_mut(child) {
                color.set_if_neq(TextColor(look.text));
            }
            if let Ok(mut icon) = icons.get_mut(child) {
                if icon.color != look.icon {
                    icon.color = look.icon;
                }
            }
        }
        background.set_if_neq(BackgroundColor(look.background));
    }
}

/// The control's kind, on the entity.
///
/// `AmbitionMenuControl<Action>` also has it, but it is generic over the
/// host's action. One restyle system serves every menu in the app.
#[derive(bevy::prelude::Component, Clone, Copy, Debug, Eq, PartialEq)]
pub struct AmbitionMenuControlKind(pub MenuControlKind);

/// Install the restyle system. Action-agnostic, so repeated installs from
/// several `install_bevy_ui_menu_actions::<A>` calls must not stack it.
pub fn install_bevy_ui_menu_restyle(app: &mut bevy::prelude::App) {
    if app.is_plugin_added::<BevyUiMenuRestylePlugin>() {
        return;
    }
    app.add_plugins(BevyUiMenuRestylePlugin);
}

/// Carries the once-only registration for [`restyle_bevy_ui_menu_controls`],
/// the hover sync that feeds it, and [`restyle_bevy_ui_menu_tabs`].
#[derive(Default)]
pub struct BevyUiMenuRestylePlugin;

impl bevy::prelude::Plugin for BevyUiMenuRestylePlugin {
    fn build(&self, app: &mut bevy::prelude::App) {
        app.init_resource::<bevy::text::RemSize>()
            .add_systems(PostUpdate, text::apply_dynamic_text.before(bevy::ui::UiSystems::Content))
            .add_systems(PostUpdate, text::fit_menu_text.after(bevy::ui::widget::text_system))
            .add_systems(PostUpdate, text::fit_menu_icons.before(bevy::ui::UiSystems::Content));
        // Every member acts on menu controls and tabs: with none (each menu
        // closed, in play) there is nothing to read or restyle.
        // Every installer of the set installs this plugin, once.
        app.configure_sets(
            bevy::prelude::Update,
            bevy::prelude::IntoScheduleConfigs::run_if(
                BevyUiMenuInteractionSet,
                a_flat_menu_is_up_or_was(),
            ),
        );
        app.add_systems(
            bevy::prelude::Update,
            sync_bevy_ui_menu_hover.in_set(BevyUiMenuInteractionSet),
        );
        // After each host's `Update`, so a cursor that moves in this frame is
        // drawn in this frame.
        app.add_systems(
            PostUpdate,
            (
                restyle_bevy_ui_menu_controls.run_if(any_with_component::<AmbitionMenuControlKind>),
                restyle_bevy_ui_menu_tabs.run_if(any_with_component::<BevyUiMenuTab>),
            ),
        );
    }
}

/// Install pointer/touch activation for the flat renderer's tab buttons.
///
/// This is separate from [`install_bevy_ui_menu_actions`] because an App may
/// render several action types, while the shared tab component/message must be
/// installed exactly once.
pub fn install_bevy_ui_menu_tabs(app: &mut App) {
    // A second installation would publish every tab gesture twice,
    // so one click would change tab and change back. Several compositions
    // call this (kaleidoscope menu, shell title screen). Keyed on a marker
    // for the system, because `add_message` is already idempotent and cannot
    // show whether the system was added.
    if app.world().contains_resource::<BevyUiMenuTabsInstalled>() {
        return;
    }
    app.init_resource::<BevyUiMenuTabsInstalled>();
    // The tab hover restyle lives in the shared restyle plugin (idempotent).
    install_bevy_ui_menu_restyle(app);
    pointer::install_messages(app);
    app.add_observer(pointer::press_tabs)
        .add_observer(pointer::release_tabs)
        .add_systems(PreUpdate, pointer::track_tab_motion
            .after(bevy::picking::PickingSystems::ProcessInput)
            .before(bevy::picking::events::pointer_events));
    app.add_message::<crate::MenuTabActivated>().add_systems(
        Update,
        pointer::finish_tabs.before(BevyUiMenuInteractionSet),
    );
}

/// Marker: [`install_bevy_ui_menu_tabs`] has registered its system in this App.
#[derive(bevy::prelude::Resource, Default)]
struct BevyUiMenuTabsInstalled;

/// Install flat scrollbar drag handling: registers the
/// [`MenuScrollDragged`](crate::MenuScrollDragged) message (idempotent if the
/// cube added it) and the press/drag/release observers and tracker. The host
/// applies the emitted fraction to its scroll window (like the cube's
/// `kaleidoscope_apply_scroll_drag`). Idempotent: each host with a scrollbar
/// calls it.
pub fn install_bevy_ui_menu_scroll(app: &mut App) {
    if app.world().contains_resource::<BevyUiMenuScrollInstalled>() {
        return;
    }
    app.init_resource::<BevyUiMenuScrollInstalled>();
    crate::install_menu_scroll_interactions(app);
    app.add_observer(bevy_ui_scrollbar_press);
    app.add_observer(bevy_ui_scrollbar_drag);
    // Maintain the last good rect before the tracker reads it each frame.
    // A scrollbar is a menu control: with no control there is no track to
    // keep and no drag of this backend's to follow.
    app.add_systems(
        Update,
        bevy_ui_maintain_track_rect
            .in_set(crate::MenuScrollGeometry::Layout)
            .run_if(a_flat_menu_is_up_or_was()),
    );
}

/// Marker: [`install_bevy_ui_menu_scroll`] has registered its observers in this App.
#[derive(bevy::prelude::Resource, Default)]
struct BevyUiMenuScrollInstalled;

#[cfg(test)]
mod tests;

mod spawn;
mod body;
pub use body::BevyUiMenuPageBodies;
mod text;
mod pointer;
pub use pointer::logical_node_rect;
use spawn::spawn_node;
