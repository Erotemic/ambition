//! Retain the active body while its model changes.

use bevy::ecs::system::SystemParam;

use super::spawn::{control_node, control_state, node_order, text_node, thumb_node, ControlParts};
use super::text::{text_got_shorter, MenuTextFit};
use super::*;

/// What the entities of one menu tree were drawn from.
#[derive(Component)]
pub(super) struct RenderedBody<Action: Send + Sync + 'static> {
    /// Each node with its sheet.
    pub(super) nodes: Vec<Option<(Entity, MenuNode<Action>, usize)>>,
    /// Each tab with its label.
    pub(super) tabs: Vec<(Entity, String)>,
    pub(super) font: Option<bevy::text::FontSource>,
    pub(super) theme: UiTheme,
}

/// Access the live bodies of flat menus.
#[derive(SystemParam)]
pub struct BevyUiMenuPageBodies<'w, 's, Action: Send + Sync + 'static> {
    bodies: Query<'w, 's, (Entity, &'static ChildOf, &'static mut RenderedBody<Action>)>,
    panels: Query<'w, 's, &'static ChildOf, With<BevyUiMenuPanel>>,
    children: Query<'w, 's, &'static Children>,
    states: Query<'w, 's, &'static mut MenuVisualState>,
    tabs: Query<'w, 's, &'static mut BevyUiMenuTab>,
}

impl<Action: Clone + PartialEq + Send + Sync + 'static> BevyUiMenuPageBodies<'_, '_, Action> {
    /// Change the tree under `root` in place to show `view`.
    ///
    /// Returns `false`, and changes nothing, when `root` has no tree or when
    /// its font, its theme or its tab labels differ. The caller then spawns a new tree.
    pub fn update<PageId>(
        &mut self,
        commands: &mut Commands,
        root: Entity,
        view: &BevyUiMenuView<'_, PageId, Action>,
        assets: Option<&AssetServer>,
        font: Option<&bevy::text::FontSource>,
    ) -> bool {
        let Self { bodies, panels, children, states, tabs } = self;
        let Some((body, _, mut rendered)) = bodies.iter_mut().find(|(_, parent, _)| {
            panels.get(parent.parent()).is_ok_and(|panel| panel.parent() == root)
        }) else {
            return false;
        };
        if rendered.font.as_ref() != font
            || rendered.theme != view.theme
            || !rendered.tabs.iter().map(|(_, label)| label).eq(view.tabs.iter().map(|tab| &tab.label))
        {
            return false;
        }
        let active_tab = view.active_tab.min(view.tabs.len().saturating_sub(1));
        for (index, (entity, _)) in rendered.tabs.iter().enumerate() {
            if let Ok(mut tab) = tabs.get_mut(*entity) {
                tab.set_if_neq(BevyUiMenuTab {
                    index,
                    active: index == active_tab,
                    focused: view.focused_tab == Some(index),
                });
            }
        }
        let mut old = std::mem::take(&mut rendered.nodes);
        let previous: Vec<_> = old.iter().map(|node| node.as_ref().map(|(_, model, _)| model)).collect();
        let matches = crate::render::match_page_nodes(&previous, &view.page.nodes);
        commands.entity(body).with_children(|body| {
            // Spawns need the body relationship. Updates use the same command buffer.
            for (index, (node, matched)) in view.page.nodes.iter().zip(matches).enumerate() {
                let sheet = view.page.sheet_of(index);
                let kept = matched.and_then(|index| old[index].take()).and_then(|(entity, before, under)| {
                    if before == *node
                        || patch_node(&mut body.commands(), children, entity, &before, node, view.surface, assets.is_some())
                    {
                        let order = node_order(node, sheet);
                        if order != node_order(&before, under) {
                            body.commands().entity(entity).insert(ZIndex(order));
                        }
                        Some(entity)
                    } else {
                        body.commands().entity(entity).despawn();
                        None
                    }
                });
                if let Some((entity, state)) = kept.zip(control_state(node, view.focused)) {
                    show_state(&mut body.commands(), states, entity, state);
                }
                let entity = kept.or_else(|| {
                    spawn_node(body, view.menu, view.surface, node, sheet, view.focused, assets, font, &view.theme)
                });
                rendered.nodes.push(entity.map(|entity| (entity, node.clone(), sheet)));
            }
        });
        for (entity, _, _) in old.into_iter().flatten() {
            commands.entity(entity).despawn();
        }
        // Siblings of one layer draw in the order of the children, and a step
        // zone must be over its row. A new node went to the end.
        let order: Vec<Entity> = rendered.nodes.iter().flatten().map(|(entity, _, _)| *entity).collect();
        let drawn = children.get(body).into_iter().flatten().filter(|child| order.contains(child));
        let kept = drawn.clone().count();
        if !drawn.eq(order.iter().take(kept)) {
            commands.entity(body).insert_children(0, &order);
        }
        true
    }
}

/// Write the cursor and the authored state on a live control. The pointer's
/// states stay, and `restyle_bevy_ui_menu_controls` draws the result.
fn show_state(
    commands: &mut Commands,
    states: &mut Query<&'static mut MenuVisualState>,
    control: Entity,
    wanted: MenuVisualState,
) {
    let Ok(mut state) = states.get_mut(control) else { return };
    if state.focused != wanted.focused {
        if wanted.focused {
            commands.entity(control).insert(BevyUiMenuFocused);
        } else {
            commands.entity(control).remove::<BevyUiMenuFocused>();
        }
    }
    let (hovered, pressed) = (state.hovered, state.pressed);
    state.set_if_neq(MenuVisualState { hovered, pressed, ..wanted });
}

/// Change the string of a live text. It starts at its first size again when
/// its box changed, or when it can be larger than the old string was.
fn patch_text(
    commands: &mut Commands,
    entity: Entity,
    (old, old_fit): (&str, MenuTextFit),
    (new, fit): (&str, MenuTextFit),
) {
    let mut text = commands.entity(entity);
    if new != old {
        text.insert(Text::new(new));
    }
    if fit != old_fit {
        text.insert(fit);
    }
    if fit != old_fit || text_got_shorter(old, new) {
        text.entry::<TextFont>().and_modify(move |mut font| font.font_size = fit.start);
    }
}

fn first_child(children: &Query<&Children>, entity: Entity) -> Option<Entity> {
    children.get(entity).ok()?.first().copied()
}

fn patch_node<Action: Clone + PartialEq + Send + Sync + 'static>(
    commands: &mut Commands,
    children: &Query<&'static Children>,
    entity: Entity,
    before: &MenuNode<Action>,
    after: &MenuNode<Action>,
    surface: Vec2,
    assets: bool,
) -> bool {
    match (before, after) {
        (
            MenuNode::Panel { rect: old_rect, color: old_color, action: old_action, .. },
            MenuNode::Panel { rect, color, action, .. },
        ) if old_action.is_some() == action.is_some() => {
            let mut panel = commands.entity(entity);
            if rect != old_rect {
                panel.insert(node_from_rect(*rect));
            }
            if color != old_color {
                panel.insert(BackgroundColor(to_color(*color)));
            }
            if rect != old_rect || action != old_action {
                if let Some(action) = action {
                    panel.insert(AmbitionMenuControl {
                        kind: MenuControlKind::Action,
                        action: Some(action.clone()),
                        focus: crate::MenuFocusKey::of(MenuControlKind::Action, *rect),
                    });
                }
            }
            true
        }
        (
            MenuNode::Text { x: old_x, y: old_y, size: old_size, text: old_text, align: old_align, color: old_color },
            MenuNode::Text { x, y, size, text, align, color },
        ) => {
            let Some(line) = first_child(children, entity) else { return false; };
            if (x, y, align) != (old_x, old_y, old_align) {
                commands.entity(entity).insert(text_node(*x, *y, *align));
            }
            patch_text(
                commands,
                line,
                (old_text, MenuTextFit::line(*old_size, surface)),
                (text, MenuTextFit::line(*size, surface)),
            );
            let mut label = commands.entity(line);
            if align != old_align {
                label.insert(TextLayout::new(to_justify(*align), bevy::text::LineBreak::NoWrap));
            }
            if color != old_color {
                label.insert(TextColor(to_color(*color)));
            }
            true
        }
        // The host owns the string, so it stays.
        (
            MenuNode::DynamicText { slot: old_slot, x: old_x, y: old_y, size: old_size, align: old_align, color: old_color },
            MenuNode::DynamicText { slot, x, y, size, align, color },
        ) if (slot, align) == (old_slot, old_align) => {
            let Some(line) = first_child(children, entity) else { return false; };
            if (x, y) != (old_x, old_y) {
                commands.entity(entity).insert(text_node(*x, *y, *align));
            }
            patch_text(
                commands,
                line,
                ("", MenuTextFit::line(*old_size, surface)),
                ("", MenuTextFit::line(*size, surface)),
            );
            if color != old_color {
                commands.entity(line).insert(TextColor(to_color(*color)));
            }
            true
        }
        // `show_state` writes the states.
        (
            MenuNode::Control { rect: old_rect, kind: old_kind, label: old_label, detail: old_detail, icon: old_icon, icon_crop: old_crop, action: old_action, thumb: old_thumb, .. },
            MenuNode::Control { rect, kind, label, detail, icon, icon_crop, action, thumb, .. },
        ) if (kind, icon, icon_crop, action.is_some()) == (old_kind, old_icon, old_crop, old_action.is_some()) => {
            let parts = ControlParts::of(after, assets);
            if parts != ControlParts::of(before, assets) { return false; }
            let Some(parts) = parts else { return false; };
            // The entities in the order that `spawn_control` made them.
            let mut drawn = children.get(entity).into_iter().flatten().copied();
            let mut texts = Vec::new();
            if parts.icon && drawn.next().is_none() { return false; }
            for (present, detail, old, new) in [
                (parts.label, false, old_label.as_str(), label.as_str()),
                (parts.detail, true, old_detail.as_deref().unwrap_or_default(), detail.as_deref().unwrap_or_default()),
            ] {
                if !present { continue; }
                let Some(text) = drawn.next().and_then(|caption| first_child(children, caption)) else { return false; };
                texts.push((
                    text,
                    (old, parts.caption_fit(*kind, *old_rect, surface, old, detail)),
                    (new, parts.caption_fit(*kind, *rect, surface, new, detail)),
                ));
            }
            let thumb_entity = drawn.next();
            if parts.thumb && thumb_entity.is_none() { return false; }

            for (text, old, new) in texts { patch_text(commands, text, old, new); }
            if let Some((thumb, entity)) = thumb.filter(|_| thumb != old_thumb).zip(thumb_entity) {
                commands.entity(entity).insert(thumb_node(thumb));
            }
            let mut control = commands.entity(entity);
            if let Some(thumb) = thumb.filter(|_| thumb != old_thumb) {
                control.insert(BevyUiMenuScrollbar { thumb });
            }
            if rect != old_rect {
                control.insert(control_node(*kind, *rect));
            }
            if (rect, action) != (old_rect, old_action) {
                control.insert(AmbitionMenuControl {
                    kind: *kind,
                    action: action.clone(),
                    focus: crate::MenuFocusKey::of(*kind, *rect),
                });
            }
            true
        }
        _ => false,
    }
}
