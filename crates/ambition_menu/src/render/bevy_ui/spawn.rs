use super::*;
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
    node: &MenuNode<Action>,
    focused: Option<crate::MenuFocusKey>,
    assets: Option<&AssetServer>,
    font: Option<&bevy::text::FontSource>,
) -> Option<Entity> where
    Action: Clone + Send + Sync + 'static,
{
    match node {
        MenuNode::Panel { rect, color, action, layer } => {
            let mut panel = body.spawn((
                node_from_rect(*rect),
                BackgroundColor(to_color(*color)),
                ZIndex(panel_order(rect, *layer)),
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
                        focus: focus_key_for(*rect),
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
        } => Some(spawn_text_line(body, menu, *x, *y, *size, text, *align, *color, font, None)),
        MenuNode::Image { rect, image, column } => {
            // No asset server (a headless app) draws no picture.
            assets.map(|assets| {
                body.spawn((
                    node_from_rect(*rect),
                    ImageNode {
                        rect: column.map(|(index, _, width)| bevy::prelude::Rect::new(
                            (index * width) as f32, 0.0, ((index + 1) * width) as f32, width as f32,
                        )),
                        ..ImageNode::new(assets.load(image.clone()))
                    },
                    ZIndex(panel_layer(rect)),
                    Name::new("picture"),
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
                *x,
                *y,
                *size,
                "",
                *align,
                *color,
                font,
                Some(*slot),
        )),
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
        } => Some(spawn_control(
                body,
                menu,
                *rect,
                *kind,
                label,
                detail.as_deref(),
                icon.as_deref(),
                *selected,
                *important,
                action,
                *dimmed,
                *thumb,
                focused,
                assets,
                font,
        )),
    }
}

pub(super) fn panel_order(rect: &MenuRect, layer: Option<f32>) -> i32 {
    layer.map_or_else(|| panel_layer(rect), |layer| 3 + (layer * 8192.0).round() as i32)
}

/// Place an absolutely positioned text node so its alignment is honored. A
/// centered line spans its container and centers in it, and a right-aligned
/// line spans up to its anchor. Only `Left` treats `x` as a left edge.
#[allow(clippy::too_many_arguments)]
fn spawn_text_line(
    body: &mut RelatedSpawnerCommands<ChildOf>,
    menu: Entity,
    x: f32,
    y: f32,
    size: f32,
    text: &str,
    align: MenuTextAlign,
    color: MenuColor,
    font: Option<&bevy::text::FontSource>,
    slot: Option<u32>,
) -> Entity {
    body.spawn((text_node(x, y, align), ZIndex(LAYER_TEXT), Pickable::IGNORE))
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
                TextFont {
                    font_size: FontSize::Px(size),
                    font: font.cloned().unwrap_or_default(),
                    ..default()
                },
                super::text::MenuTextFit::line(size),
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

/// The colour of a control's text. Black only on the bright gold highlight:
/// the teal selected-only background is dark, so it keeps light text.
///
/// One rule for the spawn and for the restyle. A control whose focus came
/// after its spawn (the launcher's cursor) kept light text on gold.
pub(super) fn control_text_color(focused: bool) -> Color {
    if focused {
        Color::BLACK
    } else {
        Color::srgba(0.90, 0.94, 1.0, 0.98)
    }
}

/// Spawn one interactive control. Tagged like the cube renderer, so the
/// host's picking and navigation map entity to action and focus the same way
/// in both backends.
fn spawn_control<Action>(
    body: &mut RelatedSpawnerCommands<ChildOf>,
    menu: Entity,
    rect: MenuRect,
    kind: MenuControlKind,
    label: &str,
    // The value a settings row shows (for example a volume number), drawn
    // like the kaleidoscope backend does (`page.rs`).
    detail: Option<&str>,
    icon: Option<&str>,
    selected: bool,
    important: bool,
    action: &Option<Action>,
    // Greyed out but focusable: dim unless the cursor is on it.
    dimmed: bool,
    thumb: Option<ScrollThumb>,
    focused_key: Option<crate::MenuFocusKey>,
    assets: Option<&AssetServer>,
    font: Option<&bevy::text::FontSource>,
) -> Entity where
    Action: Clone + Send + Sync + 'static,
{
    let is_scrollbar = matches!(kind, MenuControlKind::Scrollbar);
    let focus = focus_key_for(rect);
    let focused = focused_key == Some(focus);
    let disabled = action.is_none() && !is_scrollbar;
    let bg = if disabled || (dimmed && !focused) {
        to_color(MenuColor::DISABLED)
    } else {
        // A control spawns unhovered; `sync_bevy_ui_menu_hover` follows the
        // pointer in place.
        control_bg(kind, focused, selected, false, important)
    };
    let label_color = control_text_color(focused);

    let stacked = kind == MenuControlKind::Item;
    let mut control_node = node_from_rect(rect);
    if stacked {
        control_node.flex_direction = FlexDirection::Column;
    }
    let mut control = body.spawn((
        crate::MenuSurface(menu),
        Button,
        PickingInteraction::None,
        control_node,
        BackgroundColor(bg),
        ZIndex(LAYER_CONTROL),
        AmbitionMenuControl {
            kind,
            action: action.clone(),
            focus,
        },
        // The kind, not generic, so one restyle system serves every menu
        // whatever its action type.
        super::AmbitionMenuControlKind(kind),
        // The three states stay apart (Q70): `focused` is the cursor only, so
        // a restyle draws a selected-only control teal, as this spawn does.
        MenuVisualState {
            focused,
            selected,
            disabled,
            dimmed,
            important,
            ..default()
        },
        Name::new(if is_scrollbar { "scrollbar" } else { "control" }),
    ));

    // An item cell with an icon draws the sprite (an `ImageNode`), like the
    // cube's `spawn_icon`, tinted by state: dim when disabled (not owned),
    // warm when selected, white otherwise. Without an icon or `AssetServer`
    // (headless tests) it draws the label.
    let icon_handle = icon
        .zip(assets)
        .map(|(path, server)| server.load::<Image>(path.to_string()));
    if let Some(handle) = icon_handle {
        let tint = if disabled || dimmed {
            Color::srgba(0.55, 0.58, 0.66, 0.55)
        } else if focused || selected {
            Color::srgb(1.0, 0.95, 0.78)
        } else {
            Color::WHITE
        };
        control.with_children(|c| {
            c.spawn((
                ImageNode::new(handle).with_color(tint),
                // As large as the cell lets it be with the picture's own shape
                // (`text::fit_menu_icons`): square until the picture is loaded.
                Node {
                    width: Val::Percent(78.0),
                    max_height: Val::Percent(78.0),
                    aspect_ratio: Some(1.0),
                    flex_shrink: 0.0,
                    ..default()
                },
                super::text::MenuIcon,
                Name::new("item icon"),
                Pickable::IGNORE,
            ));
        });
    } else if !label.is_empty() {
        control.with_children(|c| {
            spawn_caption(c, label, label_color, font, false, stacked);
        });
    }
    if let Some(detail) = detail.filter(|detail| !detail.is_empty()) {
        control.with_children(|c| {
            spawn_caption(c, detail, label_color, font, true, stacked);
        });
    }

    if focused {
        control.insert(BevyUiMenuFocused);
    }

    if is_scrollbar {
        let thumb = thumb.unwrap_or(ScrollThumb {
            start: 0.0,
            size: 1.0,
        });
        control.insert(BevyUiMenuScrollbar { thumb });
        // Draw a thumb only when the list scrolls (`size < 1`), as the cube
        // does.
        if thumb.size < 1.0 {
            let (top, height) = scrollbar_thumb_layout(thumb);
            control.with_children(|track| {
                track.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Percent(0.0),
                        top: Val::Percent(top * 100.0),
                        width: Val::Percent(100.0),
                        height: Val::Percent(height * 100.0),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.85, 0.78, 0.30, 0.96)),
                    BevyUiMenuScrollbarThumb,
                    // The track owns the drag (it has `BevyUiMenuScrollbar`
                    // and the handlers). Without `IGNORE`, a press on the
                    // thumb goes to the thumb entity and the drag never
                    // starts. Same as the cube thumb.
                    Pickable::IGNORE,
                    Name::new("scrollbar thumb"),
                ));
            });
        }
    }
    control.id()
}

fn spawn_caption(
    parent: &mut RelatedSpawnerCommands<ChildOf>,
    text: &str,
    color: Color,
    font: Option<&bevy::text::FontSource>,
    detail: bool,
    stacked: bool,
) {
    parent
        .spawn((
            Node {
                flex_basis: Val::Px(0.0),
                flex_grow: if stacked && !detail { 2.0 } else { 1.0 },
                min_width: Val::Px(0.0),
                min_height: Val::Px(0.0),
                width: if stacked {
                    Val::Percent(100.0)
                } else {
                    Val::Auto
                },
                height: if stacked {
                    Val::Auto
                } else {
                    Val::Percent(100.0)
                },
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                margin: if detail && !stacked {
                    UiRect::left(Val::Vh(12.0 / 7.2))
                } else {
                    UiRect::ZERO
                },
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|caption| {
            caption.spawn((
                Text::new(text),
                Node {
                    min_width: Val::Px(0.0),
                    max_width: Val::Percent(100.0),
                    ..default()
                },
                TextFont {
                    font: font.cloned().unwrap_or_default(),
                    font_size: FontSize::Vh(CONTROL_TEXT_VH),
                    ..default()
                },
                TextColor(color),
                TextLayout::new(Justify::Center, bevy::text::LineBreak::NoWrap),
                super::text::MenuTextFit::box_size(FontSize::Vh(CONTROL_TEXT_VH)),
                Pickable::IGNORE,
            ));
        });
}
