//! Bevy-UI for the map: spawns and syncs the full-screen map panel
//! (`spawn_map_menu_with_scope` / `sync_map_menu`, rooted at `MapMenuRoot`) and the corner
//! minimap, drawing visited rooms from `MapMenuState` room geometry. Owns the
//! panel/minimap layout constants and the `short_room_label` helper.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;

use crate::ui_theme::{Ink, UiColors, UiThemes};
use super::{MapMenuState, MapRoomNode, MAP_ZOOM_MAX, MAP_ZOOM_MIN};
use ambition_platformer2d_shared_tangle::lifecycle::SessionSpawnScope;

const MAP_PANEL_WIDTH: f32 = 720.0;
const MAP_PANEL_HEIGHT: f32 = 480.0;
const MAP_PADDING: f32 = 24.0;
const MINIMAP_WIDTH: f32 = 200.0;
const MINIMAP_HEIGHT: f32 = 140.0;
const MINIMAP_PADDING: f32 = 6.0;

#[derive(Component)]
pub struct MapMenuRoot;

#[derive(Component)]
pub struct MapMenuCanvas;

#[derive(Component)]
pub struct MapMenuStatus;

#[derive(Component)]
pub struct MinimapRoot;

#[derive(Component)]
pub struct MinimapCanvas;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MapRoomBoxKind {
    Map,
    Minimap,
}

/// Persistent UI entity for a single room on the map or minimap.
///
/// One [`MapRoomBox`] per `(MapRoomBoxKind, room_id)` pair lives as long
/// as the room is in [`MapMenuState::rooms`] and its canvas is enabled.
/// `sync_map_menu` updates this entity's `Node` and colors in place when zoom,
/// visit, or active state changes, instead of respawning the subtree.
#[derive(Component)]
pub struct MapRoomBox {
    pub room_id: String,
    pub kind: MapRoomBoxKind,
    /// Most recently rendered label state for the child
    /// [`MapRoomLabel`] entity, so we can skip respawning the text
    /// when zoom / size thresholds didn't change it. `None` for
    /// canvases that render no label (minimap).
    current_label: Option<String>,
    current_font_size: f32,
    current_ink: Option<Color>,
}

#[derive(Component)]
pub struct MapRoomLabel;

/// A box of the map, and how much of the panel's alpha it has.
#[derive(Component)]
pub struct MapFrame(f32);

/// Words of the map, with their role in the theme.
#[derive(Component)]
pub struct MapWords(fn(&UiColors) -> Ink);

fn ink([r, g, b, a]: Ink) -> Color {
    Color::srgba(r, g, b, a)
}

/// The frame of the map has the theme of the game.
pub fn paint_map_frame(
    themes: UiThemes,
    mut drawn: Local<Option<UiColors>>,
    added: Query<(), Or<(Added<MapFrame>, Added<MapWords>)>>,
    mut frames: Query<(&MapFrame, &mut BackgroundColor, &mut BorderColor)>,
    mut words: Query<(&MapWords, &mut TextColor)>,
) {
    let colors = themes.here().colors;
    if *drawn == Some(colors) && added.is_empty() {
        return;
    }
    *drawn = Some(colors);
    for (frame, mut fill, mut edge) in &mut frames {
        let clear = |[r, g, b, a]: Ink| ink([r, g, b, a * frame.0]);
        fill.0 = clear(colors.panel);
        *edge = BorderColor::all(clear(colors.panel_edge));
    }
    for (role, mut text) in &mut words {
        text.0 = ink(role.0(&colors));
    }
}

/// Spawn the map and minimap under an explicit gameplay-session owner.
///
/// Every host calls this when an Ambition gameplay session activates, so the
/// roots are absent at the title and are retired by the exact session cleanup.
/// There is deliberately no unscoped convenience wrapper: an unowned map root
/// survives session teardown, and no host ever wanted one.
pub fn spawn_map_menu_with_scope(commands: &mut Commands, scope: SessionSpawnScope) {
    let mut root_commands = commands.spawn((
        Button,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Percent(50.0),
            margin: UiRect {
                left: Val::Px(-MAP_PANEL_WIDTH * 0.5),
                top: Val::Px(-MAP_PANEL_HEIGHT * 0.5),
                ..default()
            },
            width: Val::Px(MAP_PANEL_WIDTH),
            height: Val::Px(MAP_PANEL_HEIGHT),
            padding: UiRect::all(Val::Px(MAP_PADDING)),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(8.0),
            ..default()
        },
        BackgroundColor::default(),
        BorderColor::default(),
        MapFrame(1.0),
        ZIndex(60),
        Visibility::Hidden,
        MapMenuRoot,
        Name::new("Map menu root"),
    ));
    scope.apply_to(&mut root_commands);
    let root = root_commands.id();
    let title = commands
        .spawn((
            Text::new("MAP"),
            TextFont {
                font_size: FontSize::Px(22.0),
                ..default()
            },
            MapWords(|colors| colors.title),
            Name::new("Map title"),
        ))
        .id();
    let status = commands
        .spawn((
            Text::new("0 rooms visited"),
            TextFont {
                font_size: FontSize::Px(14.0),
                ..default()
            },
            MapWords(|colors| colors.text_dim),
            MapMenuStatus,
            Name::new("Map status"),
        ))
        .id();
    let canvas = commands
        .spawn((
            Node {
                position_type: PositionType::Relative,
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.25)),
            MapMenuCanvas,
            Name::new("Map canvas"),
        ))
        .id();
    commands.entity(root).add_children(&[title, status, canvas]);

    let mut minimap_root_commands = commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: Val::Px(12.0),
            top: Val::Px(12.0),
            width: Val::Px(MINIMAP_WIDTH),
            height: Val::Px(MINIMAP_HEIGHT),
            padding: UiRect::all(Val::Px(MINIMAP_PADDING)),
            ..default()
        },
        BackgroundColor::default(),
        BorderColor::default(),
        // The game shows through the small map.
        MapFrame(0.85),
        ZIndex(40),
        Visibility::Hidden,
        MinimapRoot,
        Name::new("Minimap root"),
    ));
    scope.apply_to(&mut minimap_root_commands);
    let minimap_root = minimap_root_commands.id();
    let minimap_canvas = commands
        .spawn((
            Node {
                position_type: PositionType::Relative,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            MinimapCanvas,
            Name::new("Minimap canvas"),
        ))
        .id();
    commands
        .entity(minimap_root)
        .add_children(&[minimap_canvas]);
}

/// Visual produced for a single room on a single canvas this frame.
/// `paint_room_boxes` builds these and `sync_map_menu` reconciles them
/// against the live [`MapRoomBox`] entities.
struct RoomVisual {
    left: f32,
    top: f32,
    width: f32,
    height: f32,
    color: Color,
    border: Color,
    /// `None` when the canvas style asks for no labels.
    label: Option<RoomLabel>,
}

struct RoomLabel {
    ink: Color,
    text: String,
    font_size: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn sync_map_menu(
    mut commands: Commands,
    map: Res<MapMenuState>,
    room: ambition_platformer2d_world::rooms::PrimaryLiveRoomSpec,
    mut shown: Local<(String, Option<UiColors>)>,
    themes: UiThemes,
    mut roots: Query<&mut Visibility, (With<MapMenuRoot>, Without<MinimapRoot>)>,
    mut minimap_roots: Query<&mut Visibility, (With<MinimapRoot>, Without<MapMenuRoot>)>,
    canvases: Query<Entity, With<MapMenuCanvas>>,
    minimap_canvases: Query<Entity, With<MinimapCanvas>>,
    mut status: Query<&mut Text, With<MapMenuStatus>>,
    mut boxes: Query<(
        Entity,
        &mut MapRoomBox,
        &mut Node,
        &mut BackgroundColor,
        &mut BorderColor,
        Option<&Children>,
    )>,
    mut labels: Query<(&mut Text, &mut TextFont, &mut TextColor), (With<MapRoomLabel>, Without<MapMenuStatus>)>,
) {
    if let Ok(mut visibility) = roots.single_mut() {
        visibility.set_if_neq(if map.open { Visibility::Visible } else { Visibility::Hidden });
    }
    if let Ok(mut visibility) = minimap_roots.single_mut() {
        visibility.set_if_neq(if map.minimap_enabled { Visibility::Visible } else { Visibility::Hidden });
    }
    if !map.open && !map.minimap_enabled {
        // Both canvases off — drop every persistent box once, then skip
        // rebuild until the player toggles either back on.
        for (entity, _, _, _, _, _) in &boxes {
            commands.entity(entity).despawn();
        }
        return;
    }

    // The map shows one room as active: the room of the primary seat. With
    // two live rooms there is no sole room, and the map must not go still.
    let Some(active_id) = room.spec().map(|spec| spec.id.clone()) else {
        return;
    };
    // The status counts the rooms of the active room's world (each world file
    // has its own coordinates); the canvases draw its region
    // (`compute_canvas_visuals`).
    let active_world = map
        .rooms
        .iter()
        .find(|node| node.id == active_id)
        .map(|node| node.world.as_str());
    let rooms: Vec<&MapRoomNode> = map
        .rooms
        .iter()
        .filter(|node| Some(node.world.as_str()) == active_world)
        .collect();
    if let Ok(mut text) = status.single_mut() {
        text.set_if_neq(Text(format!(
            "{} of {} rooms visited — {} active   |   zoom {:.2}x   (+ / − adjust, 0 reset)   |   {}",
            rooms
                .iter()
                .filter(|node| map.visited.contains(&node.id))
                .count(),
            rooms.len(),
            active_id,
            map.zoom,
            if map.reveal_all { "developer map: all rooms (F: fog of war)" } else { "fog of war (F: developer map)" },
        )));
    }

    // Skip the reconciliation pass when nothing material changed this
    // frame. Visibility / status text above stay unconditional because
    // they're cheap and depend on inputs not all covered by `is_changed`.
    // The active room changes when the primary body crosses, which changes
    // no resource here, so the last active room is kept.
    let colors = themes.here().colors;
    if !map.is_changed() && !room.is_changed() && shown.0 == active_id && shown.1 == Some(colors) {
        return;
    }
    *shown = (active_id.clone(), Some(colors));

    // Compute desired (kind, room_id) → RoomVisual for every enabled canvas.
    let mut desired: HashMap<(MapRoomBoxKind, String), RoomVisual> = HashMap::new();
    if map.open {
        compute_canvas_visuals(
            &mut desired,
            &colors,
            MapRoomBoxKind::Map,
            &map,
            &active_id,
            MAP_PANEL_WIDTH - MAP_PADDING * 2.0,
            MAP_PANEL_HEIGHT - MAP_PADDING * 2.0 - 60.0,
            MapLabelStyle::Full,
            map.zoom,
        );
    }
    if map.minimap_enabled {
        compute_canvas_visuals(
            &mut desired,
            &colors,
            MapRoomBoxKind::Minimap,
            &map,
            &active_id,
            MINIMAP_WIDTH - MINIMAP_PADDING * 2.0,
            MINIMAP_HEIGHT - MINIMAP_PADDING * 2.0,
            MapLabelStyle::None,
            1.0,
        );
    }

    // Pass 1: walk existing boxes, mutate matches in place, despawn stragglers.
    let mut seen: HashSet<(MapRoomBoxKind, String)> = HashSet::new();
    for (entity, mut room_box, mut node, mut bg, mut border, children) in &mut boxes {
        let key = (room_box.kind, room_box.room_id.clone());
        if let Some(visual) = desired.get(&key) {
            apply_visual_to_node(&mut node, visual);
            *bg = BackgroundColor(visual.color);
            *border = BorderColor::all(visual.border);
            reconcile_label(
                &mut commands,
                entity,
                children,
                &mut room_box,
                visual,
                &mut labels,
            );
            seen.insert(key);
        } else {
            commands.entity(entity).despawn();
        }
    }

    // Pass 2: spawn boxes for desired entries we did not find above.
    let Ok(map_canvas) = canvases.single() else {
        return;
    };
    let minimap_canvas = minimap_canvases.single().ok();
    for (key, visual) in desired {
        if seen.contains(&key) {
            continue;
        }
        let canvas = match key.0 {
            MapRoomBoxKind::Map => map_canvas,
            MapRoomBoxKind::Minimap => {
                let Some(canvas) = minimap_canvas else {
                    continue;
                };
                canvas
            }
        };
        let (kind, room_id) = key;
        spawn_room_box(&mut commands, canvas, kind, room_id, visual);
    }
}

fn apply_visual_to_node(node: &mut Node, visual: &RoomVisual) {
    node.position_type = PositionType::Absolute;
    node.left = Val::Px(visual.left);
    node.top = Val::Px(visual.top);
    node.width = Val::Px(visual.width.max(8.0));
    node.height = Val::Px(visual.height.max(8.0));
    node.padding = UiRect::all(Val::Px(2.0));
}

fn reconcile_label(
    commands: &mut Commands,
    box_entity: Entity,
    children: Option<&Children>,
    room_box: &mut MapRoomBox,
    visual: &RoomVisual,
    labels: &mut Query<(&mut Text, &mut TextFont, &mut TextColor), (With<MapRoomLabel>, Without<MapMenuStatus>)>,
) {
    match &visual.label {
        Some(label) => {
            if room_box.current_label.as_deref() == Some(label.text.as_str())
                && (room_box.current_font_size - label.font_size).abs() < 0.01
                && room_box.current_ink == Some(label.ink)
            {
                return;
            }
            // Find the existing label child, if any, and mutate it.
            if let Some(children) = children {
                for child in children.iter() {
                    if let Ok((mut text, mut font, mut color)) = labels.get_mut(child) {
                        color.0 = label.ink;
                        **text = label.text.clone();
                        font.font_size = FontSize::Px(label.font_size);
                        room_box.current_label = Some(label.text.clone());
                        room_box.current_font_size = label.font_size;
                        room_box.current_ink = Some(label.ink);
                        return;
                    }
                }
            }
            // No existing label child — spawn one.
            let label_entity = commands
                .spawn((
                    Text::new(label.text.clone()),
                    TextFont {
                        font_size: FontSize::Px(label.font_size),
                        ..default()
                    },
                    TextColor(label.ink),
                    MapRoomLabel,
                ))
                .id();
            commands.entity(box_entity).add_child(label_entity);
            room_box.current_label = Some(label.text.clone());
            room_box.current_font_size = label.font_size;
            room_box.current_ink = Some(label.ink);
        }
        None => {
            // No label desired (minimap). Despawn any existing label child.
            if let Some(children) = children {
                for child in children.iter() {
                    if labels.get(child).is_ok() {
                        commands.entity(child).despawn();
                    }
                }
            }
            room_box.current_label = None;
            room_box.current_font_size = 0.0;
        }
    }
}

fn spawn_room_box(
    commands: &mut Commands,
    canvas: Entity,
    kind: MapRoomBoxKind,
    room_id: String,
    visual: RoomVisual,
) {
    let mut node = Node::default();
    apply_visual_to_node(&mut node, &visual);
    let mut entity = commands.spawn((
        node,
        BackgroundColor(visual.color),
        BorderColor::all(visual.border),
        MapRoomBox {
            room_id: room_id.clone(),
            kind,
            current_label: visual.label.as_ref().map(|l| l.text.clone()),
            current_ink: visual.label.as_ref().map(|l| l.ink),
            current_font_size: visual.label.as_ref().map(|l| l.font_size).unwrap_or(0.0),
        },
        Name::new(format!("MapRoom {}", room_id)),
    ));
    if let Some(label) = &visual.label {
        let text = label.text.clone();
        let (font_size, label_ink) = (label.font_size, label.ink);
        entity.with_children(|parent| {
            parent.spawn((
                Text::new(text),
                TextFont {
                    font_size: FontSize::Px(font_size),
                    ..default()
                },
                TextColor(label_ink),
                MapRoomLabel,
            ));
        });
    }
    let entity_id = entity.id();
    commands.entity(canvas).add_child(entity_id);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MapLabelStyle {
    Full,
    #[allow(dead_code)]
    Short,
    None,
}

/// The rooms of the player's region on one canvas, from the same
/// [`map_view`](super::view::map_view) as the menu's Map page: one model of
/// regions, fog and windowing, drawn here in the engine's plain style.
#[allow(clippy::too_many_arguments)]
fn compute_canvas_visuals(
    desired: &mut HashMap<(MapRoomBoxKind, String), RoomVisual>,
    colors: &UiColors,
    kind: MapRoomBoxKind,
    map: &MapMenuState,
    active: &str,
    canvas_w: f32,
    canvas_h: f32,
    label_style: MapLabelStyle,
    zoom: f32,
) {
    let Some(view) = super::view::map_view(map, active, canvas_w / canvas_h) else {
        return;
    };
    // Zoomed in, about the player's room; zoomed out, about the canvas.
    let zoom = zoom.clamp(MAP_ZOOM_MIN, MAP_ZOOM_MAX);
    let canvas = Vec2::new(canvas_w, canvas_h);
    let pivot = match view.rooms.iter().find(|r| r.here) {
        Some(here) if zoom > 1.0001 => (here.min + here.size * 0.5) * canvas,
        _ => canvas * 0.5,
    };
    let place = |p: Vec2| (p * canvas - pivot) * zoom + canvas * 0.5;

    for room in &view.rooms {
        let color = if room.here {
            ink(colors.map_here)
        } else if room.visited {
            ink(colors.map_seen)
        } else {
            ink(colors.map_unseen)
        };
        let border = if room.here {
            ink(colors.title)
        } else if room.visited {
            ink(colors.panel_edge)
        } else {
            ink(colors.map_unseen)
        };
        let min = place(room.min);
        let size = room.size * canvas * zoom;

        let label = match label_style {
            MapLabelStyle::None => None,
            MapLabelStyle::Short => Some(RoomLabel {
                ink: ink(colors.map_text),
                text: short_room_label(&room.id),
                font_size: 10.0,
            }),
            MapLabelStyle::Full => {
                // The room's name (`view::map_label`).
                let text = if size.x >= 80.0 {
                    super::view::map_label(&room.title)
                } else {
                    short_room_label(&room.id)
                };
                let font_size = if size.x >= 120.0 { 12.0 } else { 9.0 };
                Some(RoomLabel { text, font_size, ink: ink(colors.map_text) })
            }
        };

        desired.insert(
            (kind, room.id.clone()),
            RoomVisual {
                left: min.x,
                top: min.y,
                width: size.x,
                height: size.y,
                color,
                border,
                label,
            },
        );
    }
}

pub(super) fn short_room_label(id: &str) -> String {
    let parts: Vec<&str> = id.split('_').collect();
    if parts.len() <= 1 {
        id.chars().take(8).collect::<String>().to_uppercase()
    } else {
        parts
            .iter()
            .filter_map(|p| p.chars().next())
            .map(|c| c.to_ascii_uppercase())
            .collect::<String>()
    }
}
