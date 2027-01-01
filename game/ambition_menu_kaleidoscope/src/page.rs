//! Build one menu page's 3D scene: the panels, text, controls and scrollbar a
//! `MenuPageModel` describes, spawned as children under the page's own root.
//!
//! The page is DRAWN here and decided elsewhere — nothing in this module reads
//! input or advances a selection. Each node's root records the node it draws
//! ([`RenderedNode`]), which is what `reconcile` rewrites in place when a later
//! publication changes it. `apply_dynamic_text` refreshes host-filled lines in
//! place the same way.

use super::*;
pub(super) fn render_page_model<PageId, Action>(
    ui: &mut ChildSpawnerCommands,
    materials: &mut Assets<StandardMaterial>,
    asset_server: &AssetServer,
    config: &KaleidoscopeMenuConfig,
    menu: Entity,
    model: &MenuPageModel<PageId, Action>,
    active: bool,
) where
    Action: Clone + Send + Sync + 'static,
{
    // One full-page background at the dedicated background depth.
    spawn_panel(
        ui,
        materials,
        MenuRect::new(0.0, 0.0, 100.0, 100.0),
        menu_color(model.background),
        None::<Action>,
        active,
    );
    if config.draw_edge_frame {
        spawn_cube_edge_frame(ui, materials, &config.look, active);
    }
    if config.draw_nav_arrows {
        spawn_nav_arrows(ui, materials, &config.look, active);
    }
    for (index, node) in model.nodes.iter().enumerate() {
        spawn_node(
            ui,
            materials,
            asset_server,
            config,
            menu,
            index,
            node,
            model.sheet_of(index),
            active,
        );
    }
}

/// Spawn one page-model node under a face and record which node it draws, so
/// `reconcile` can later rewrite it in place instead of respawning it.
pub(super) fn spawn_node<Action>(
    ui: &mut ChildSpawnerCommands,
    materials: &mut Assets<StandardMaterial>,
    asset_server: &AssetServer,
    config: &KaleidoscopeMenuConfig,
    menu: Entity,
    index: usize,
    node: &MenuNode<Action>,
    sheet: usize,
    active: bool,
) where
    Action: Clone + Send + Sync + 'static,
{
    let root = match node {
        MenuNode::Panel {
            rect,
            color,
            action,
            ..
        } => spawn_panel_at_depth(
            ui,
            materials,
            *rect,
            menu_color(*color),
            action.clone(),
            node_depth(node, sheet),
            active,
        ),
        MenuNode::Text {
            x,
            y,
            size,
            text,
            align,
            color,
        } => spawn_text(
            ui,
            materials,
            *x,
            *y,
            *size,
            text,
            menu_align(*align),
            menu_srgba(*color),
            active,
            None,
        ),
        MenuNode::Image { rect, image, column, .. } => {
            let handle = asset_server.load::<Image>(image.clone());
            let material = materials.add(picture_material(handle, *column));
            ui.spawn((
                Name::new("menu picture"),
                KaleidoscopeFade { base_alpha: 1.0 },
                rect_layout(*rect),
                UiMeshPlane3d,
                MeshMaterial3d(material),
                Pickable::IGNORE,
            ))
            .id()
        }
        MenuNode::DynamicText {
            slot,
            x,
            y,
            size,
            align,
            color,
        } => {
            // Spawned EMPTY; the host fills it in place by `slot` (see
            // `MenuDynamicText`). This keeps cursor-dependent text out of the
            // baked page data so a hover does not rebuild the face.
            spawn_text(
                ui,
                materials,
                *x,
                *y,
                *size,
                "",
                menu_align(*align),
                menu_srgba(*color),
                active,
                Some(MenuDynamicText { slot: *slot }),
            )
        }
        MenuNode::Control {
            rect,
            kind,
            label,
            detail,
            icon,
            selected,
            important,
            action,
            dimmed,
            thumb,
            ..
        } => {
            let (root, parts) = spawn_control(
                ui,
                materials,
                asset_server,
                config,
                *rect,
                *kind,
                label,
                detail.as_deref(),
                icon.as_deref(),
                *selected,
                *important,
                action.clone(),
                *dimmed,
                *thumb,
                active,
            );
            ui.commands().entity(root).insert(parts);
            root
        }
    };
    ui.commands().entity(root).insert((
        plane_depth(node_depth(node, sheet), active),
        ambition_menu::MenuSurface(menu),
        RenderedNode {
            index,
            node: node.clone(),
            sheet,
        },
    ));
}

/// The one place that says how far in front of its face a node of the page is.
/// The sheet comes first ([`MenuPageModel::cover`]), then the band of its kind.
/// The parts of a control are its children and move with it.
///
/// Each plane writes its depth (solid panels and pictures), so the depth test
/// keeps this order from each angle. Only text and the icons of controls are
/// blended, and they are in front of the planes that they lie on.
pub(super) fn node_depth<Action>(node: &MenuNode<Action>, sheet: usize) -> f32 {
    // Keep the layered panels and pictures between the page and its text.
    let layered = |layer: f32| -0.12 - 0.72 * layer;
    let band = match node {
        MenuNode::Panel { rect, action, layer, .. } => {
            layer.map_or_else(|| panel_depth(*rect, action.is_some()), layered)
        }
        MenuNode::Image { layer, .. } => layer.map_or(DEPTH_CARD, layered),
        MenuNode::Text { y, .. } | MenuNode::DynamicText { y, .. } => text_depth(*y),
        MenuNode::Control { rect, kind, action, .. } => control_plane_depth(*rect, *kind, action.is_some()),
    };
    band - DEPTH_OF_A_SHEET * sheet as f32
}

fn spawn_panel<Action>(
    ui: &mut ChildSpawnerCommands,
    materials: &mut Assets<StandardMaterial>,
    rect: MenuRect,
    color: Color,
    action: Option<Action>,
    active: bool,
) -> Entity
where
    Action: Clone + Send + Sync + 'static,
{
    let depth = panel_depth(rect, action.is_some());
    spawn_panel_at_depth(ui, materials, rect, color, action, depth, active)
}

fn spawn_panel_at_depth<Action>(
    ui: &mut ChildSpawnerCommands,
    materials: &mut Assets<StandardMaterial>,
    rect: MenuRect,
    color: Color,
    action: Option<Action>,
    depth: f32,
    active: bool,
) -> Entity
where
    Action: Clone + Send + Sync + 'static,
{
    let base_alpha = color.alpha();
    let material = materials.add(solid_material(color));
    let mut entity = ui.spawn((
        Name::new("panel"),
        rect_layout(rect),
        plane_depth(depth, active),
        super::PanelQuad,
        MeshMaterial3d(material),
        KaleidoscopeFade { base_alpha },
    ));
    if let Some(action) = action {
        entity.insert((
            AmbitionMenuControl {
                kind: MenuControlKind::Action,
                action: Some(action),
                focus: MenuFocusKey::default(),
            },
            // Mark as an interactive control so the `cube_3d_picking` candidate query
            // (filtered `With<KaleidoscopeControlStyle>`) treats an actionable panel as a
            // pick target, exactly like a `spawn_control` button.
            KaleidoscopeControlStyle {
                kind: MenuControlKind::Action,
                important: false,
                disabled: false,
                dimmed: false,
            },
        ));
        if active {
            entity.insert(KaleidoscopeActiveFaceControl);
        }
    } else {
        entity.insert(Pickable::IGNORE);
    }
    entity.id()
}

#[allow(clippy::too_many_arguments)]
fn spawn_text(
    ui: &mut ChildSpawnerCommands,
    materials: &mut Assets<StandardMaterial>,
    x: f32,
    y: f32,
    size: f32,
    text: &str,
    align: TextAlign,
    color: Srgba,
    active: bool,
    // When set, tags the text as a host-filled dynamic line (its content is
    // rewritten in place by `slot`), so cursor-dependent text needs no rebuild.
    dynamic: Option<MenuDynamicText>,
) -> Entity {
    let base_alpha = color.alpha;
    let material = materials.add(StandardMaterial {
        base_color_texture: Some(TextAtlas::DEFAULT_IMAGE),
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        unlit: true,
        ..default()
    });
    let mut entity = ui.spawn((
        Name::new("text"),
        KaleidoscopeFade { base_alpha },
        text_layout(x, y),
        plane_depth(text_depth(y), active),
        UiTextSize::from(Rh(size)),
        TextWidthLimit::at(x),
        Text3d::new(text.to_string()),
        text_styling(color, align),
        MeshMaterial3d(material),
        Mesh3d::default(),
        Pickable::IGNORE,
    ));
    if let Some(dynamic) = dynamic {
        // Pair the marker with the live content channel (starts empty); the host
        // writes the string and `apply_dynamic_text` copies it into the `Text3d`.
        entity.insert((dynamic, MenuDynamicTextContent::default()));
    }
    entity.id()
}

/// The text of a control, with the colour it has while the control is not lit.
#[derive(Component)]
pub(super) struct ControlText(Srgba);

/// The text on a lit control: the light text cannot be read on its bright plane.
const LIT_TEXT_COLOR: Srgba = Srgba::rgb(0.05, 0.05, 0.08);

/// Write a control's text dark while the control is lit.
pub(super) fn sync_control_text_color(
    controls: Query<&MenuVisualState>,
    mut texts: Query<(&ChildOf, &ControlText, &mut Text3dStyling)>,
) {
    for (parent, text, mut styling) in &mut texts {
        let lit = controls.get(parent.parent()).is_ok_and(|state| state.focused || state.selected || state.hovered);
        let color = if lit { LIT_TEXT_COLOR } else { text.0 };
        if styling.color != color {
            styling.color = color;
        }
    }
}

/// Copy each [`MenuDynamicTextContent`] the host has changed into its entity's
/// `Text3d`, so a host can rewrite a dynamic line in place (no rebuild). Only
/// changed contents are touched (cheap, idempotent).
pub(super) fn apply_dynamic_text(
    mut texts: Query<(&MenuDynamicTextContent, &mut Text3d), Changed<MenuDynamicTextContent>>,
) {
    for (content, mut text) in &mut texts {
        *text = Text3d::new(content.0.clone());
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_control<Action>(
    ui: &mut ChildSpawnerCommands,
    materials: &mut Assets<StandardMaterial>,
    asset_server: &AssetServer,
    config: &KaleidoscopeMenuConfig,
    rect: MenuRect,
    kind: MenuControlKind,
    label: &str,
    detail: Option<&str>,
    icon: Option<&str>,
    selected: bool,
    important: bool,
    action: Option<Action>,
    // Greyed out but focusable: grey until the cursor is on it, and it keeps
    // its selection corners.
    dimmed: bool,
    thumb: Option<ScrollThumb>,
    active: bool,
) -> (Entity, ControlParts)
where
    Action: Clone + Send + Sync + 'static,
{
    let is_scrollbar = matches!(kind, MenuControlKind::Scrollbar);
    let disabled = control_disabled(kind, action.is_some());
    let color = control_spawn_color(&config.look, kind, disabled || (dimmed && !selected), selected, important);
    let base_alpha = color.alpha();
    let material = materials.add(solid_material(color));
    let control_depth = control_plane_depth(rect, kind, action.is_some());
    let mut parts = ControlParts::default();
    let mut entity = ui.spawn((
        Name::new("control"),
        rect_layout(rect),
        plane_depth(control_depth, active),
        UiMeshPlane3d,
        MeshMaterial3d(material),
        AmbitionMenuControl {
            kind,
            action,
            focus: MenuFocusKey::of(kind, rect),
        },
        KaleidoscopeControlStyle {
            kind,
            important,
            disabled,
            dimmed,
        },
        control_visual_state(selected, disabled, false),
        KaleidoscopeFade { base_alpha },
    ));
    // Only controls on the active face are highlight-eligible (focus keys collide
    // across the cube's simultaneously-spawned faces).
    if active {
        entity.insert(KaleidoscopeActiveFaceControl);
    }
    // Feature C: a scrollbar is a DRAGGABLE control even with no `action` (it emits
    // `MenuScrollDragged` via the drag observers, not a click action). Tag it so the
    // projection system + drag observers can find it, and keep it pickable below
    // (the `is_scrollbar` exception to the `disabled` IGNORE rule).
    if is_scrollbar {
        entity.insert(MenuScrollbar::default());
        // Fix 1: draw the bright THUMB as a child of the dim track, sized + positioned
        // by the host-supplied fractions. Only when the list actually scrolls
        // (`size < 1`); a full-size thumb means the list fits, so no thumb is drawn.
        if let Some(thumb) = thumb {
            if thumb.size < 1.0 {
                entity.with_children(|children| {
                    parts.thumb = Some(spawn_scrollbar_thumb(children, materials, &config.look, thumb, active));
                });
            }
        }
    }
    // Disabled controls never participate in picking. Enabled controls are pickable
    // only when the host wants Bevy picking (`pickable_controls`); a host with its
    // own manual hit-test (the demo) keeps them `Pickable::IGNORE`. A scrollbar is the
    // exception: it is pickable (for drag) whenever picking is on, action or not.
    if (disabled && !is_scrollbar) || !config.pickable_controls {
        entity.insert(Pickable::IGNORE);
    }
    let draw_corners = config.draw_selection_corners;
    // The icon image (if any) is tinted by the control's owned/selected/equipped
    // state so the same focus styling reads on the picture as on a text cell:
    // dim when disabled (un-owned), bright-gold-ish when selected, full white
    // otherwise. Equipped (`important`) keeps full brightness but the cell bg
    // already carries the equipped accent, so the icon stays crisp white.
    let icon_handle = icon.map(|path| asset_server.load::<Image>(path.to_string()));
    let icon_tint = control_icon_tint(&config.look, disabled || dimmed, selected);
    entity.with_children(|children| {
        // Spawn the selection corners on every focusable (actionable, non-scrollbar)
        // cell, but HIDDEN — `sync_selection_corner_visuals` reveals the focused
        // control's set in place. (Pre-click-fix this was baked from `selected`; the
        // build is now cursor-independent so the cursor visual is applied at runtime.)
        if draw_corners && !disabled && !is_scrollbar {
            spawn_selection_corners(children, materials, active);
        }
        if let Some(icon_handle) = icon_handle {
            // An item icon REPLACES the cell's text label (the name moves to the
            // detail panel). Centred, inset inside the cell so the cell bg + the
            // selection accent stay visible as a frame around the picture.
            parts.icon = Some(spawn_icon(
                children,
                materials,
                icon_handle,
                icon_tint,
                active,
            ));
        } else {
            parts.label = Some(spawn_text(
                children,
                materials,
                50.0,
                if kind == MenuControlKind::Item { 34.0 } else { CONTROL_LABEL_Y },
                control_label_size(kind),
                label,
                TextAlign::Center,
                CONTROL_LABEL_COLOR,
                active,
                None,
            ));
        }
        // The short action hint sits under the label, or lower under an icon.
        if let Some(detail) = detail {
            parts.detail = Some(spawn_text(
                children,
                materials,
                50.0,
                if kind == MenuControlKind::Item { 88.0 } else { control_detail_y(icon.is_some()) },
                if kind == MenuControlKind::Item { 22.0 } else { 10.5 },
                detail,
                TextAlign::Center,
                CONTROL_DETAIL_COLOR,
                active,
                None,
            ));
        }
    });
    for (text, color) in [(parts.label, CONTROL_LABEL_COLOR), (parts.detail, CONTROL_DETAIL_COLOR)] {
        if let Some(text) = text {
            entity.commands().entity(text).insert(ControlText(color));
        }
    }
    (entity.id(), parts)
}

/// Fix 1: render the bright scrollbar THUMB as a child of the dim track. The
/// thumb's geometry is given as track fractions (`0..=1`); since it is a child of
/// the track plane, its `window` layout is relative to the track (0..100%), so the
/// thumb spans the full track width with `y = start*100%` and `height = size*100%`.
/// It sits a hair in front of the track ([`DEPTH_SCROLLBAR_THUMB`]) so the two solid
/// planes never z-fight. `Pickable::IGNORE`: the track owns the drag.
fn spawn_scrollbar_thumb(
    ui: &mut ChildSpawnerCommands,
    materials: &mut Assets<StandardMaterial>,
    look: &KaleidoscopeLook,
    thumb: ScrollThumb,
    active: bool,
) -> Entity {
    let color = look.scrollbar_thumb;
    let base_alpha = color.alpha();
    let material = materials.add(solid_material(color));
    ui.spawn((
        Name::new("scrollbar thumb"),
        KaleidoscopeFade { base_alpha },
        thumb_layout(thumb),
        plane_depth(DEPTH_SCROLLBAR_THUMB, active),
        UiMeshPlane3d,
        MeshMaterial3d(material),
        Pickable::IGNORE,
    ))
    .id()
}

/// The picture of an icon plane, which keeps the picture's shape.
#[derive(Component, Clone)]
pub(super) struct IconPicture(pub(super) Handle<Image>);

/// Give each icon plane the shape of its picture, once the picture is loaded.
/// Until then it is square, as almost each icon is.
pub(super) fn fit_icons(images: Option<Res<Assets<Image>>>, mut icons: Query<(Ref<IconPicture>, &mut UiLayout)>) {
    let Some(images) = images else { return };
    let loaded = images.is_changed();
    for (icon, mut layout) in &mut icons {
        if !loaded && !icon.is_changed() {
            continue;
        }
        let Some(size) = images.get(&icon.0).map(|image| image.size_f32()) else { continue };
        let fitted = UiLayout::solid().size((Ab(size.x), Ab(size.y))).pack();
        if *layout != fitted {
            *layout = fitted;
        }
    }
}

/// Render an item's icon as a textured plane inside a control cell.
///
/// An unlit, `AlphaMode::Blend`, double-sided (`cull_mode: None`) `StandardMaterial`
/// whose `base_color_texture` is the item sprite and whose `base_color` is the
/// owned/selected tint — so the sprite respects the same focus styling a text cell
/// would. The plane is centred in an inset window, so the cell bg and
/// the selection corner-brackets frame the picture, and it keeps the picture's own
/// shape there whatever shape the cell has ([`fit_icons`]). `Pickable::IGNORE`: the
/// parent control plane owns the click, the icon is pure decoration on top of it.
fn spawn_icon(
    ui: &mut ChildSpawnerCommands,
    materials: &mut Assets<StandardMaterial>,
    image: Handle<Image>,
    tint: Color,
    active: bool,
) -> Entity {
    let base_alpha = tint.alpha();
    let material = materials.add(icon_material(image.clone(), tint));
    let mut icon = Entity::PLACEHOLDER;
    ui.spawn((
        Name::new("item icon window"),
        UiLayout::window()
            .x(Rl(10.0))
            .y(Rl(10.0))
            .width(Rl(80.0))
            .height(Rh(70.0))
            .anchor(Anchor::TOP_LEFT)
            .pack(),
        plane_depth(DEPTH_ICON, active),
        Pickable::IGNORE,
    ))
    .with_children(|window| {
        icon = window
            .spawn((
                Name::new("item icon"),
                IconPicture(image),
                KaleidoscopeFade { base_alpha },
                UiLayout::solid().size((Ab(1.0), Ab(1.0))).pack(),
                // Sit just in front of the cell background / selection accent, behind the
                // top text band so any overlaid hint stays readable.
                plane_depth(DEPTH_ICON, active),
                UiMeshPlane3d,
                MeshMaterial3d(material),
                Pickable::IGNORE,
            ))
            .id();
    });
    icon
}

fn spawn_selection_corners(
    ui: &mut ChildSpawnerCommands,
    materials: &mut Assets<StandardMaterial>,
    active: bool,
) {
    let color = Color::WHITE;
    let base_alpha = color.alpha();
    // PERF: all 8 corner pieces are the SAME white plane, toggled
    // only by VISIBILITY (`sync_selection_corner_visuals`) and never recolored, so
    // they share ONE material handle instead of each `materials.add()`-ing its own
    // (8 -> 1 per control; ~190 -> 24 across the inventory grid — fewer
    // StandardMaterial assets + GPU bind groups).
    let material = materials.add(solid_material(color));
    let l = 23.0;
    let t = 6.0;
    let pieces = [
        (0.0, 0.0, l, t),
        (0.0, 0.0, t, l),
        (100.0 - l, 0.0, l, t),
        (100.0 - t, 0.0, t, l),
        (0.0, 100.0 - t, l, t),
        (0.0, 100.0 - l, t, l),
        (100.0 - l, 100.0 - t, l, t),
        (100.0 - t, 100.0 - l, t, l),
    ];
    for (x, y, w, h) in pieces {
        spawn_corner_piece(ui, material.clone(), x, y, w, h, base_alpha, active);
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_corner_piece(
    ui: &mut ChildSpawnerCommands,
    material: Handle<StandardMaterial>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    base_alpha: f32,
    active: bool,
) {
    ui.spawn((
        Name::new("selection corner"),
        SelectionCorner,
        // Start hidden; `sync_selection_corner_visuals` reveals the corners of the
        // focused control in place (the page is built cursor-independent so clicks
        // survive — see the click-fix — so the cursor visual can't be baked here).
        Visibility::Hidden,
        KaleidoscopeFade { base_alpha },
        UiLayout::window()
            .x(Rl(x))
            .y(Rl(y))
            .width(Rl(w))
            .height(Rh(h))
            .anchor(Anchor::TOP_LEFT)
            .pack(),
        plane_depth(DEPTH_SELECTION, active),
        UiMeshPlane3d,
        MeshMaterial3d(material),
        Pickable::IGNORE,
    ));
}

/// Draw the left/right page-navigation affordance buttons on a face (the L/R
/// "switch subscreen" arrows). Ported from the demo's per-face `add_edge_buttons`
/// (same rects/look), but decorative here: the lib is generic over the host's
/// `Action`, and the host already owns page cycling via input. They render the
/// affordance from ONE place so both the demo and the game show them.
fn spawn_nav_arrows(
    ui: &mut ChildSpawnerCommands,
    materials: &mut Assets<StandardMaterial>,
    look: &KaleidoscopeLook,
    active: bool,
) {
    // Match the demo's edge-button placement and the unselected Action color.
    let bg = look.action;
    let left = MenuRect::new(1.8, 43.5, 7.5, 13.0);
    let right = MenuRect::new(90.7, 43.5, 7.5, 13.0);
    spawn_panel_at_depth(
        ui,
        materials,
        left,
        bg,
        None::<Action0>,
        DEPTH_ACTION,
        active,
    );
    spawn_panel_at_depth(
        ui,
        materials,
        right,
        bg,
        None::<Action0>,
        DEPTH_ACTION,
        active,
    );
    let glyph = Srgba::rgb_u8(242, 234, 200);
    spawn_text(
        ui,
        materials,
        left.x + left.w * 0.5,
        left.y + left.h * 0.5,
        5.0,
        "<",
        TextAlign::Center,
        glyph,
        active,
        None,
    );
    spawn_text(
        ui,
        materials,
        right.x + right.w * 0.5,
        right.y + right.h * 0.5,
        5.0,
        ">",
        TextAlign::Center,
        glyph,
        active,
        None,
    );
}

fn spawn_cube_edge_frame(
    ui: &mut ChildSpawnerCommands,
    materials: &mut Assets<StandardMaterial>,
    look: &KaleidoscopeLook,
    active: bool,
) {
    let color = look.edge_frame;
    // Cube borders sit in their own deterministic depth band so they do not
    // shimmer against the page/panel edges while the cube rotates.
    spawn_panel_at_depth(
        ui,
        materials,
        MenuRect::new(0.0, 0.0, 100.0, 0.7),
        color,
        None::<Action0>,
        DEPTH_EDGE,
        active,
    );
    spawn_panel_at_depth(
        ui,
        materials,
        MenuRect::new(0.0, 99.3, 100.0, 0.7),
        color,
        None::<Action0>,
        DEPTH_EDGE,
        active,
    );
    spawn_panel_at_depth(
        ui,
        materials,
        MenuRect::new(0.0, 0.0, 0.7, 100.0),
        color,
        None::<Action0>,
        DEPTH_EDGE,
        active,
    );
    spawn_panel_at_depth(
        ui,
        materials,
        MenuRect::new(99.3, 0.0, 0.7, 100.0),
        color,
        None::<Action0>,
        DEPTH_EDGE,
        active,
    );
}

/// Zero-sized stand-in `Action` for non-interactive decoration spawns (edges).
#[derive(Clone)]
enum Action0 {}

fn page_depth(depth: f32, active: bool) -> f32 {
    if active {
        depth
    } else {
        depth * 0.28
    }
}

pub(super) fn text_depth(y: f32) -> f32 {
    DEPTH_TEXT_TOP - (y.round() % 37.0) * 0.0008
}

/// `color`'s rgb with an explicit `alpha` (Feature B). Used so a control/panel
/// material starts at its design alpha and [`fade_kaleidoscope_materials`] can scale
/// that alpha by the open `amount` without losing the rgb.
/// The alpha mode a SOLID (untextured) plane is born with.
///
/// This is the mode `fade_kaleidoscope_materials` would set on the same frame:
/// solid planes are always `Opaque` so depth bands resolve; only textured
/// planes cross-fade. Spawning `Blend` and correcting later would change the
/// pipeline key on every rebuild, and under Bevy 0.19 the plane would sit in
/// no render phase for one frame and flash.
pub(super) fn solid_plane_alpha_mode() -> AlphaMode {
    AlphaMode::Opaque
}

pub(super) fn fade_color(color: Color, alpha: f32) -> Color {
    let s = color.to_srgba();
    Color::srgba(s.red, s.green, s.blue, alpha)
}

/// A plane's depth band before the active-face scaling. Kept beside its
/// `UiDepth` so a face that becomes, or stops being, the active one can
/// re-derive every plane's depth in place (`reconcile::set_face_active`).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(super) struct PlaneDepth(pub(super) f32);

pub(super) fn plane_depth(depth: f32, active: bool) -> (PlaneDepth, UiDepth) {
    (PlaneDepth(depth), UiDepth::Set(page_depth(depth, active)))
}

pub(super) fn active_depth(depth: PlaneDepth, active: bool) -> UiDepth {
    UiDepth::Set(page_depth(depth.0, active))
}

/// The page-model node a face child draws, and its position in the model.
///
/// The value a node was spawned from is what `reconcile` diffs the next
/// publication against, so a changed node is rewritten on the entities already
/// drawing it rather than respawned.
#[derive(Component, Clone, Debug, PartialEq)]
pub struct RenderedNode<Action> {
    pub index: usize,
    pub node: MenuNode<Action>,
    /// The covers under the node ([`MenuPageModel::sheet_of`]).
    pub sheet: usize,
}

/// The child entities that carry a control's content: what `reconcile`
/// rewrites when only the content changed.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct ControlParts {
    pub(super) label: Option<Entity>,
    pub(super) detail: Option<Entity>,
    pub(super) icon: Option<Entity>,
    pub(super) thumb: Option<Entity>,
}

pub(super) const CONTROL_LABEL_Y: f32 = 44.0;
pub(super) const CONTROL_LABEL_COLOR: Srgba =
    Srgba::rgb(242.0 / 255.0, 234.0 / 255.0, 200.0 / 255.0);
pub(super) const CONTROL_DETAIL_COLOR: Srgba =
    Srgba::rgb(185.0 / 255.0, 196.0 / 255.0, 210.0 / 255.0);

/// The detail line's height: under the label, or lower under an icon.
pub(super) fn control_detail_y(has_icon: bool) -> f32 {
    if has_icon {
        86.0
    } else {
        76.0
    }
}

pub(super) fn control_label_size(kind: MenuControlKind) -> f32 {
    match kind {
        MenuControlKind::Item => 30.0,
        // System option rows want a noticeably bigger label than a generic
        // action button: the System face shows few, tall rows, so a larger
        // Rh-relative font keeps them readable and centered.
        MenuControlKind::OptionToggle => 34.0,
        _ => 22.0,
    }
}

/// A control with no action is greyed out — except a scrollbar, which drives
/// scroll by drag rather than by an action and is live without one.
pub(super) fn control_disabled(kind: MenuControlKind, has_action: bool) -> bool {
    !has_action && !matches!(kind, MenuControlKind::Scrollbar)
}

/// The colour a control is born with. The scrollbar track is dim: it is the
/// full-height channel behind the brighter thumb and must not read as a solid
/// bright blob.
pub(super) fn control_spawn_color(
    look: &KaleidoscopeLook,
    kind: MenuControlKind,
    disabled: bool,
    selected: bool,
    important: bool,
) -> Color {
    if disabled {
        look.disabled
    } else if matches!(kind, MenuControlKind::Scrollbar) {
        look.scrollbar_track
    } else {
        look.control_color(kind, selected, important)
    }
}

/// The depth band a control's plane sits in.
pub(super) fn control_plane_depth(rect: MenuRect, kind: MenuControlKind, has_action: bool) -> f32 {
    if matches!(kind, MenuControlKind::Scrollbar) {
        // Dedicated band — never coplanar with the panel it overlays (no z-fight).
        DEPTH_SCROLLBAR
    } else if has_action && is_edge_button_rect(rect) {
        // Edge page-turn buttons (the narrow flanking L/R controls) live in their
        // own band so they don't z-fight with the item-grid action planes (both
        // would otherwise resolve to DEPTH_ACTION and flicker as the ring rotates).
        DEPTH_EDGE_BUTTON
    } else {
        panel_depth(rect, has_action)
    }
}

/// A control's visual state as the page model states it. The host's focus
/// writer then moves `focused` with the cursor; `hovered` belongs to picking.
pub(super) fn control_visual_state(
    selected: bool,
    disabled: bool,
    hovered: bool,
) -> MenuVisualState {
    MenuVisualState {
        focused: selected,
        selected,
        disabled,
        hovered,
        ..Default::default()
    }
}

/// An item icon's tint follows the same focus styling a text cell would: dim
/// when disabled (un-owned), warm when selected, white otherwise.
pub(super) fn control_icon_tint(look: &KaleidoscopeLook, disabled: bool, selected: bool) -> Color {
    if disabled {
        look.icon_disabled
    } else if selected {
        look.icon_selected
    } else {
        Color::WHITE
    }
}

pub(super) fn rect_layout(rect: MenuRect) -> UiLayout {
    UiLayout::window()
        .x(Rl(rect.x))
        .y(Rl(rect.y))
        .width(Rl(rect.w))
        .height(Rh(rect.h))
        .anchor(Anchor::TOP_LEFT)
        .pack()
}

fn text_layout(x: f32, y: f32) -> UiLayout {
    UiLayout::window()
        .x(Rl(x))
        .y(Rl(y))
        .anchor(Anchor::CENTER)
        .pack()
}

/// The thumb is a child of the track, so its window is track-relative: the full
/// width, `start` down and `size` tall, as track fractions.
pub(super) fn thumb_layout(thumb: ScrollThumb) -> UiLayout {
    let (y, size) = scrollbar_thumb_layout(thumb);
    UiLayout::window()
        .x(Rl(0.0))
        .y(Rl(y * 100.0))
        .width(Rl(100.0))
        .height(Rh(size * 100.0))
        .anchor(Anchor::TOP_LEFT)
        .pack()
}

pub(super) fn text_styling(color: Srgba, align: TextAlign) -> Text3dStyling {
    Text3dStyling {
        size: 64.0,
        color,
        align,
        font: Arc::from(FONT_FAMILY),
        weight: Weight::BOLD,
        ..Default::default()
    }
}

/// An untextured plane's material, born in its final alpha mode.
pub(super) fn solid_material(color: Color) -> StandardMaterial {
    StandardMaterial {
        base_color: fade_color(color, color.alpha()),
        alpha_mode: solid_plane_alpha_mode(),
        cull_mode: None,
        unlit: true,
        ..default()
    }
}

/// The material of a picture on the page. Its clear parts are cut out by
/// coverage, and the rest writes depth as a solid plane does. A blended plane
/// writes none: the renderer then sorts it by the distance of its middle, and
/// that order changes while the cube turns.
pub(super) fn picture_material(image: Handle<Image>, column: Option<(u32, u32, u32)>) -> StandardMaterial {
    let mut material = icon_material(image, Color::WHITE);
    material.alpha_mode = AlphaMode::AlphaToCoverage;
    if let Some((index, count, _)) = column {
        let width = 1.0 / count as f32;
        material.uv_transform = bevy::math::Affine2::from_scale_angle_translation(
            Vec2::new(width, 1.0), 0.0, Vec2::new(index as f32 * width, 0.0),
        );
    }
    material
}

pub(super) fn icon_material(image: Handle<Image>, tint: Color) -> StandardMaterial {
    StandardMaterial {
        base_color: tint,
        base_color_texture: Some(image),
        alpha_mode: AlphaMode::Blend,
        cull_mode: None,
        unlit: true,
        ..default()
    }
}

/// Text must fit inside the horizontal space around its anchor.
#[derive(Component)]
pub(super) struct TextWidthLimit(f32);

impl TextWidthLimit {
    pub(super) fn at(x: f32) -> Self {
        Self((x.min(100.0 - x) * 0.018).max(0.0))
    }
}

pub(super) fn fit_text_width(
    parents: Query<&Dimension>,
    mut texts: Query<(&ChildOf, &TextWidthLimit, &Dimension, &Text3dDimensionOut, &mut Transform)>,
) {
    for (parent, limit, dimension, shaped, mut transform) in &mut texts {
        let Ok(container) = parents.get(parent.parent()) else { continue };
        if shaped.dimension.x <= 0.0 { continue; }
        let width = dimension.x.min(container.x * limit.0);
        let scale = width / shaped.dimension.x;
        if transform.scale.x != scale || transform.scale.y != scale {
            transform.scale.x = scale;
            transform.scale.y = scale;
        }
    }
}

#[cfg(test)]
mod text_fit_tests {
    use super::*;

    #[test]
    fn text_recovers_its_requested_size_without_changing_another_container() {
        let mut app = App::new();
        app.add_systems(Update, fit_text_width);
        let parent = app.world_mut().spawn(Dimension::from(Vec2::new(100.0, 100.0))).id();
        let other = app.world_mut().spawn(Dimension::from(Vec2::new(300.0, 100.0))).id();
        let mut shaped = Text3dDimensionOut::default();
        shaped.dimension = Vec2::new(200.0, 20.0);
        let text = app.world_mut().spawn((ChildOf(parent), TextWidthLimit::at(50.0),
            Dimension::from(Vec2::new(200.0, 20.0)), shaped, Transform::default())).id();
        let mut shaped = Text3dDimensionOut::default();
        shaped.dimension = Vec2::new(200.0, 20.0);
        let second = app.world_mut().spawn((ChildOf(other), TextWidthLimit::at(50.0),
            Dimension::from(Vec2::new(200.0, 20.0)), shaped, Transform::default())).id();
        app.update();
        assert!(app.world().get::<Transform>(text).unwrap().scale.x < 1.0);
        assert_eq!(app.world().get::<Transform>(second).unwrap().scale, Vec3::ONE);
        *app.world_mut().get_mut::<Dimension>(parent).unwrap() = Dimension::from(Vec2::new(400.0, 100.0));
        app.update();
        assert_eq!(app.world().get::<Transform>(text).unwrap().scale, Vec3::ONE);
        assert_eq!(app.world().get::<Transform>(second).unwrap().scale, Vec3::ONE);
    }
}
