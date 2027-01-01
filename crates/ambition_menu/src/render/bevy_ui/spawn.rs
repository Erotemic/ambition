use super::*;
use super::text::{RowCaption, VALUE_WIDTH};

/// Background panels sort by size, like the cube's DEPTH_BACKGROUND /
/// LARGE_PANEL / CARD bands: a near-full-page panel is furthest back.
pub(super) fn panel_layer(rect: &MenuRect) -> i32 {
    if rect.w > 98.0 && rect.h > 98.0 {
        0
    } else if rect.w > 40.0 || rect.h > 35.0 {
        1
    } else {
        2
    }
}

/// Spawn one [`MenuNode`] into the body container.
pub(super) fn spawn_node<Action>(
    body: &mut RelatedSpawnerCommands<ChildOf>,
    menu: Entity,
    surface: Vec2,
    node: &MenuNode<Action>,
    sheet: usize,
    focused: Option<crate::MenuFocusKey>,
    assets: Option<&AssetServer>,
    font: Option<&bevy::text::FontSource>,
    theme: &UiTheme,
) -> Option<Entity> where
    Action: Clone + Send + Sync + 'static,
{
    let entity = match node {
        MenuNode::Panel { rect, color, action, .. } => {
            let mut panel = body.spawn((
                node_from_rect(*rect),
                BackgroundColor(to_color(*color)),
                Name::new("panel"),
            ));
            if let Some(action) = action {
                panel.insert((
                    crate::MenuSurface(menu),
                    Button,
                    PickingInteraction::None,
                    AmbitionMenuControl {
                        kind: MenuControlKind::Action,
                        action: Some(action.clone()),
                        focus: crate::MenuFocusKey::of(MenuControlKind::Action, *rect),
                    },
                ));
            } else {
                panel.insert(Pickable::IGNORE);
            }
            Some(panel.id())
        }
        MenuNode::Text {
            x,
            y,
            size,
            text,
            align,
            color,
        } => Some(spawn_text_line(body, menu, surface, *x, *y, *size, text, *align, *color, font, None)),
        MenuNode::Image { rect, image, part, .. } => {
            // No asset server (a headless app) draws no picture.
            assets.map(|assets| {
                body.spawn((
                    node_from_rect(*rect),
                    ImageNode {
                        rect: part.map(|part| part.rect),
                        // A part fills its rectangle, as on the cube.
                        image_mode: if part.is_some() {
                            bevy::ui::widget::NodeImageMode::Stretch
                        } else {
                            default()
                        },
                        ..ImageNode::new(image.load(assets))
                    },
                    Name::new("picture"),
                    Pickable::IGNORE,
                )).id()
            })
        }
        MenuNode::DynamicText {
            slot,
            x,
            y,
            size,
            align,
            color,
        } => Some(spawn_text_line(
                body,
                menu,
                surface,
                *x,
                *y,
                *size,
                "",
                *align,
                *color,
                font,
                Some(*slot),
        )),
        MenuNode::Control { .. } => spawn_control(body, menu, surface, node, focused, assets, font, theme),
    }?;
    body.commands().entity(entity).insert(ZIndex(node_order(node, sheet)));
    Some(entity)
}

/// The one place that orders the nodes of a page: by sheet
/// ([`MenuPageModel::cover`]), then panels, controls and text.
pub(super) fn node_order<Action>(node: &MenuNode<Action>, sheet: usize) -> i32 {
    let order = match node {
        MenuNode::Panel { rect, layer, .. } | MenuNode::Image { rect, layer, .. } => {
            layer.map_or_else(|| panel_layer(rect), |layer| 3 + (layer * 8192.0).round() as i32)
        }
        MenuNode::Control { .. } => LAYER_CONTROL,
        MenuNode::Text { .. } | MenuNode::DynamicText { .. } => LAYER_TEXT,
    };
    order + sheet as i32 * LAYERS_OF_A_SHEET
}

/// Place an absolutely positioned text node so its alignment is honored. A
/// centered line spans its container and centers in it, and a right-aligned
/// line spans up to its anchor. Only `Left` treats `x` as a left edge.
#[allow(clippy::too_many_arguments)]
fn spawn_text_line(
    body: &mut RelatedSpawnerCommands<ChildOf>,
    menu: Entity,
    surface: Vec2,
    x: f32,
    y: f32,
    size: f32,
    text: &str,
    align: MenuTextAlign,
    color: MenuColor,
    font: Option<&bevy::text::FontSource>,
    slot: Option<u32>,
) -> Entity {
    let fit = super::text::MenuTextFit::line(size, surface);
    body.spawn((text_node(x, y, align), Pickable::IGNORE))
        .with_children(|line| {
            let mut entity = line.spawn((
                crate::MenuSurface(menu),
                Text::new(text),
                Node {
                    min_width: Val::Px(0.0),
                    max_width: Val::Percent(100.0),
                    ..default()
                },
                TextColor(to_color(color)),
                fit.text_font(font),
                fit,
                TextLayout::new(to_justify(align), bevy::text::LineBreak::NoWrap),
                Pickable::IGNORE,
            ));
            if let Some(slot) = slot {
                entity.insert((
                    crate::MenuDynamicText { slot },
                    crate::MenuDynamicTextContent(String::new()),
                ));
            }
        }).id()
}

pub(super) fn text_node(x: f32, y: f32, align: MenuTextAlign) -> Node {
    let (left, width) = match align {
        MenuTextAlign::Left => (Val::Percent(x), Val::Percent(100.0 - x)),
        MenuTextAlign::Center => (
            Val::Percent((2.0 * x - 100.0).max(0.0)),
            Val::Percent(2.0 * x.min(100.0 - x)),
        ),
        MenuTextAlign::Right => (Val::Percent(0.0), Val::Percent(x)),
    };
    Node {
        position_type: PositionType::Absolute,
        left,
        width,
        top: Val::Percent(y),
        justify_content: match align {
            MenuTextAlign::Left => JustifyContent::Start,
            MenuTextAlign::Center => JustifyContent::Center,
            MenuTextAlign::Right => JustifyContent::End,
        },
        ..default()
    }
}

/// The colours of one control.
pub(super) struct ControlLook {
    pub(super) background: Color,
    pub(super) text: Color,
    pub(super) icon: Color,
}

/// One rule for the spawn and for the restyle, so a control that gets the
/// cursor later looks like one that spawned with it.
pub(super) fn control_look(colors: &UiColors, kind: MenuControlKind, state: &MenuVisualState) -> ControlLook {
    // A dimmed control is grey only while the cursor is elsewhere: the
    // cursor is drawn on it like on any other control.
    let dimmed_away = state.dimmed && !(state.focused || state.hovered);
    ControlLook {
        background: if state.disabled || dimmed_away {
            ink(colors.row_off)
        } else {
            control_bg(colors, kind, state.focused, state.selected, state.hovered, state.important)
        },
        text: ink(if state.focused && !state.disabled { colors.text_on_cursor } else { colors.text }),
        // Dim when not available, warm when selected, white otherwise.
        icon: if state.disabled || state.dimmed {
            Color::srgba(0.55, 0.58, 0.66, 0.55)
        } else if state.focused || state.selected {
            Color::srgb(1.0, 0.95, 0.78)
        } else {
            Color::WHITE
        },
    }
}

/// The state that `node` and the cursor give a control. `None` for another node.
///
/// The three states stay apart (Q70): `focused` is the cursor only, so a
/// selected-only control draws teal.
pub(super) fn control_state<Action>(
    node: &MenuNode<Action>,
    focused: Option<crate::MenuFocusKey>,
) -> Option<MenuVisualState> {
    let MenuNode::Control { rect, kind, selected, important, action, dimmed, .. } = node else {
        return None;
    };
    Some(MenuVisualState {
        focused: focused == Some(crate::MenuFocusKey::of(*kind, *rect)),
        selected: *selected,
        disabled: action.is_none() && *kind != MenuControlKind::Scrollbar,
        dimmed: *dimmed,
        important: *important,
        ..default()
    })
}

/// The entities that a control draws under itself, in this order.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct ControlParts {
    pub(super) icon: bool,
    pub(super) label: bool,
    pub(super) detail: bool,
    pub(super) thumb: bool,
    /// A row with a picture or a value, also when the value is empty: its label
    /// is at the left, so each label of a list starts at one place.
    pub(super) sided: bool,
}

impl ControlParts {
    /// Without an `AssetServer` (headless tests) an icon draws as the label.
    pub(super) fn of<Action>(node: &MenuNode<Action>, assets: bool) -> Option<Self> {
        let MenuNode::Control { kind, label, detail, icon, thumb, .. } = node else {
            return None;
        };
        let icon = icon.is_some() && assets;
        Some(Self {
            icon,
            // A picture stands for an item's name. A row has room for both.
            label: !label.is_empty() && !(icon && *kind == MenuControlKind::Item),
            detail: detail.as_ref().is_some_and(|detail| !detail.is_empty()),
            // Draw a thumb only when the list scrolls, as the cube does.
            thumb: *kind == MenuControlKind::Scrollbar && thumb.is_some_and(|thumb| thumb.size < 1.0),
            sided: *kind != MenuControlKind::Item && (icon || detail.is_some()),
        })
    }

    /// The caption's part of its control's height. A row puts its captions
    /// side by side, and an item cell puts them one above the other.
    fn height_share(self, kind: MenuControlKind, detail: bool) -> f32 {
        match (kind == MenuControlKind::Item, self.icon, detail) {
            (true, true, _) => 1.0 - ICON_SHARE,
            (true, false, true) if self.label => 1.0 / 3.0,
            (true, false, false) if self.detail => 2.0 / 3.0,
            _ => 1.0,
        }
    }

    pub(super) fn caption_fit(
        self,
        kind: MenuControlKind,
        rect: MenuRect,
        surface: Vec2,
        text: &str,
        detail: bool,
    ) -> super::text::MenuTextFit {
        let height = menu_page_size(surface).y * rect.h / 100.0 * self.height_share(kind, detail);
        let fit = super::text::MenuTextFit::caption(text, height, surface);
        if kind == MenuControlKind::Item {
            fit
        } else {
            fit.in_row(if detail { RowCaption::Value } else { RowCaption::Label })
        }
    }
}

/// As large as the control lets it be with the picture's own shape
/// (`text::fit_menu_icons`): square until the picture is loaded.
fn icon_node(kind: MenuControlKind) -> Node {
    let share = Val::Percent(ICON_SHARE * 100.0);
    let node = Node { aspect_ratio: Some(1.0), flex_shrink: 0.0, ..default() };
    if kind == MenuControlKind::Item {
        Node { width: share, max_height: share, ..node }
    } else {
        Node { height: share, margin: UiRect::left(Val::Vh(12.0 / 7.2)), ..node }
    }
}

/// The most of an item cell's width and height that its picture takes.
const ICON_SHARE: f32 = 0.78;

pub(super) fn control_node(kind: MenuControlKind, rect: MenuRect) -> Node {
    let mut node = node_from_rect(rect);
    if kind == MenuControlKind::Item {
        node.flex_direction = FlexDirection::Column;
    }
    node
}

pub(super) fn thumb_node(thumb: ScrollThumb) -> Node {
    let (top, height) = scrollbar_thumb_layout(thumb);
    Node {
        position_type: PositionType::Absolute,
        left: Val::Percent(0.0),
        top: Val::Percent(top * 100.0),
        width: Val::Percent(100.0),
        height: Val::Percent(height * 100.0),
        ..default()
    }
}

/// Spawn one interactive control. Tagged like the cube renderer, so the
/// host's picking and navigation map entity to action and focus the same way
/// in both backends.
fn spawn_control<Action>(
    body: &mut RelatedSpawnerCommands<ChildOf>,
    menu: Entity,
    surface: Vec2,
    node: &MenuNode<Action>,
    focused: Option<crate::MenuFocusKey>,
    assets: Option<&AssetServer>,
    font: Option<&bevy::text::FontSource>,
    theme: &UiTheme,
) -> Option<Entity> where
    Action: Clone + Send + Sync + 'static,
{
    let MenuNode::Control { rect, kind, label, detail, icon, icon_crop, action, thumb, .. } = node else {
        return None;
    };
    let (rect, kind) = (*rect, *kind);
    let state = control_state(node, focused)?;
    let parts = ControlParts::of(node, assets.is_some())?;
    let look = control_look(&theme.colors, kind, &state);
    let is_scrollbar = kind == MenuControlKind::Scrollbar;
    let mut control = body.spawn((
        crate::MenuSurface(menu),
        Button,
        PickingInteraction::None,
        control_node(kind, rect),
        BackgroundColor(look.background),
        AmbitionMenuControl {
            kind,
            action: action.clone(),
            focus: crate::MenuFocusKey::of(kind, rect),
        },
        // The kind, not generic, so one restyle system serves every menu
        // whatever its action type.
        super::AmbitionMenuControlKind(kind),
        super::MenuTheme(*theme),
        state,
        Name::new(if is_scrollbar { "scrollbar" } else { "control" }),
    ));
    control.with_children(|c| {
        if let Some((path, server)) = icon.as_ref().zip(assets) {
            c.spawn((
                ImageNode {
                    rect: icon_crop.map(|(x, y, w, h)| {
                        bevy::prelude::Rect::from_corners(Vec2::new(x as f32, y as f32), Vec2::new((x + w) as f32, (y + h) as f32))
                    }),
                    color: look.icon,
                    ..ImageNode::new(server.load::<Image>(path.clone()))
                },
                icon_node(kind),
                super::text::MenuIcon,
                Name::new("item icon"),
                Pickable::IGNORE,
            ));
        }
        if parts.label {
            let fit = parts.caption_fit(kind, rect, surface, label, false);
            spawn_caption(c, label, look.text, font, fit, caption_node(kind, parts.sided, false));
        }
        // The value a settings row shows (for example a volume number), drawn
        // like the kaleidoscope backend does (`page.rs`).
        if let Some(detail) = detail.as_ref().filter(|_| parts.detail) {
            let fit = parts.caption_fit(kind, rect, surface, detail, true);
            let mut node = caption_node(kind, parts.sided, true);
            if kind == MenuControlKind::Item && !parts.label {
                // Under a flat picture there is more room, and the words of
                // each cell have one size.
                node.max_height = Val::Percent((1.0 - ICON_SHARE) * 100.0);
            }
            spawn_caption(c, detail, look.text, font, fit, node);
        }
        if let Some(thumb) = thumb.filter(|_| parts.thumb) {
            c.spawn((
                thumb_node(thumb),
                BackgroundColor(ink(theme.colors.scroll_thumb)),
                BevyUiMenuScrollbarThumb,
                // The track owns the drag (it has `BevyUiMenuScrollbar`
                // and the handlers). Without `IGNORE`, a press on the
                // thumb goes to the thumb entity and the drag never
                // starts. Same as the cube thumb.
                Pickable::IGNORE,
                Name::new("scrollbar thumb"),
            ));
        }
    });
    if state.focused {
        control.insert(BevyUiMenuFocused);
    }
    if is_scrollbar {
        control.insert(BevyUiMenuScrollbar {
            thumb: thumb.unwrap_or(ScrollThumb { start: 0.0, size: 1.0 }),
        });
    }
    Some(control.id())
}

/// The box of a control's label or detail.
fn caption_node(kind: MenuControlKind, sided: bool, detail: bool) -> Node {
    let node = Node {
        flex_basis: Val::Px(0.0),
        flex_grow: 1.0,
        min_width: Val::Px(0.0),
        min_height: Val::Px(0.0),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    };
    if kind == MenuControlKind::Item {
        return Node {
            flex_grow: if detail { 1.0 } else { 2.0 },
            width: Val::Percent(100.0),
            ..node
        };
    }
    let node = Node { height: Val::Percent(100.0), overflow: Overflow::clip(), ..node };
    let gap = Val::Vh(12.0 / 7.2);
    match (sided, detail) {
        (false, _) => node,
        (true, false) => Node {
            justify_content: JustifyContent::FlexStart,
            margin: UiRect::left(gap),
            ..node
        },
        (true, true) => Node {
            flex_basis: Val::Auto,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            max_width: Val::Percent(VALUE_WIDTH * 100.0),
            justify_content: JustifyContent::FlexStart,
            margin: UiRect::horizontal(gap),
            ..node
        },
    }
}

fn spawn_caption(
    parent: &mut RelatedSpawnerCommands<ChildOf>,
    text: &str,
    color: Color,
    font: Option<&bevy::text::FontSource>,
    fit: super::text::MenuTextFit,
    node: Node,
) {
    // A text at the start of its box keeps its own width, and the box cuts it.
    let sided = node.justify_content == JustifyContent::FlexStart;
    parent
        .spawn((node, Pickable::IGNORE))
        .with_children(|caption| {
            caption.spawn((
                Text::new(text),
                Node {
                    min_width: Val::Px(0.0),
                    max_width: if sided { Val::Auto } else { Val::Percent(100.0) },
                    flex_shrink: if sided { 0.0 } else { 1.0 },
                    ..default()
                },
                fit.text_font(font),
                TextColor(color),
                TextLayout::new(
                    if sided { Justify::Left } else { Justify::Center },
                    bevy::text::LineBreak::NoWrap,
                ),
                fit,
                Pickable::IGNORE,
            ));
        });
}
