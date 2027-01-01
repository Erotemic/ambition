//! The renderer for a game's declared HUD readouts.
//!
//! This module draws whatever the active route declared, and knows nothing
//! about what it means. It spawns one text node per
//! [`HudSlotSpec`](ambition_platformer2d_shared_tangle::gameplay_presentation::HudSlotSpec)
//! and mirrors the matching
//! [`HudReadouts`](ambition_platformer2d_shared_tangle::gameplay_presentation::HudReadouts)
//! entry into it every frame. Labels such as "RINGS" or "SCORE" are strings a
//! game writes; none appear here.
//!
//! Placement uses the same ladder as the built-in HUD: ask [`hud_region`] for
//! the slot's region, use it when the active profile reserves a surround big
//! enough, otherwise overlay gameplay. A readout knows its own size.
//!
//! [`hud_region`]:
//!     ambition_platformer2d_shared_tangle::gameplay_presentation::ResolvedGameplayPresentation::hud_region

use ambition_sprite_sheet::character::CharacterColorShift;
use bevy::prelude::*;

use ambition_platformer2d_shared_tangle::{
    gameplay_presentation::{
        ActiveHudDeclaration, HudAudience, HudFigure, HudKey, HudReadouts, HudSeats, HudSlotSpec, HudValuesSet,
        ResolvedGameplayPresentation, ScreenOccluder, ScreenRect, SurroundRegion,
    },
    lifecycle::{ActiveSessionScope, SessionSpawnScope, SpawnSessionScopedExt},
};

use super::{HUD_MARGIN, OVERLAY_ANCHOR};

/// Root of a game's declared HUD.
///
/// Public on purpose: a demo's OV1 guard uses it to tell UI the engine
/// dragged in (forbidden) from UI this game declared (allowed).
#[derive(Component)]
pub struct DeclaredHudRoot;

/// Does the declared HUD own this node — as its root, or at any depth beneath?
///
/// Ownership is the whole subtree. `DeclaredHudRoot` is on the panel and the
/// slot; the portrait, stock row, pips, and count are unmarked children. A
/// guard that asks only `Without<DeclaredHudRoot>` would call a demo's allowed
/// HUD an engine violation.
///
/// This lives beside the marker so every demo's `ov1_draws_the_world` guard
/// uses one definition instead of copies that drift.
///
/// Walks to the top, not one level: the stock pips are grandchildren
/// (root, panel, stock row, pip).
pub fn declared_hud_owns(world: &World, entity: Entity) -> bool {
    let mut cursor = entity;
    loop {
        if world.get::<DeclaredHudRoot>(cursor).is_some() {
            return true;
        }
        match world.get::<bevy::prelude::ChildOf>(cursor) {
            Some(parent) => cursor = parent.0,
            None => return false,
        }
    }
}

/// One declared readout's text node, tagged with its slot id and its declared
/// font size.
///
/// The declared size is stored, not read back from the live `TextFont`,
/// because the emphasis scale is applied every frame. Scaling the current size
/// would compound and grow the readout without limit.
#[derive(Component)]
pub struct DeclaredHudSlot(pub HudKey, pub f32);

/// Slot ids are stable identities, not cache keys for appearance. Retaining the
/// full spec lets a route update font, colour, centering, order, or region while
/// keeping the same id and still receive a rebuilt node.
#[derive(Component, Clone, Debug)]
pub struct DeclaredHudSpec(HudSlotSpec);

/// Gap between stacked readouts in the same region.
const SLOT_GAP: f32 = 6.0;

/// Bevy's default line height, `LineHeight::RelativeToFont(1.2)`.
///
/// Mirrored, not read: the spawned nodes use the default. If a slot ever
/// declares its own line height, use that value instead.
const LINE_HEIGHT_FACTOR: f32 = 1.2;

/// The picture before the words of a readout, and each picture of a row, beside
/// the size of the words.
const PICTURE_SIZE: f32 = 1.35;
/// The space after a picture, as a part of it.
const PICTURE_GAP: f32 = 0.18;
/// A row of pictures goes on below after this many.
const PIPS_IN_A_ROW: u32 = 10;
/// The colour that an empty picture is drawn through.
const EMPTY_PICTURE: Color = Color::srgba(0.10, 0.09, 0.14, 0.62);

/// The dark plate behind the words of a slot, for a slot that has one. It
/// covers the picture before them also.
#[derive(Component)]
pub struct DeclaredHudPlate(HudKey);

/// How far a plate goes past the words, beside their size.
const PLATE_MARGIN: Vec2 = Vec2::new(0.4, 0.15);

/// How much room the words of a slot take, with line breaks: as they were
/// laid out last frame, or an estimate before that.
fn words_size(spec: &HudSlotSpec, text: &str, measured: Option<Vec2>) -> Vec2 {
    // `ComputedNode` is last frame's value, because UI layout runs in
    // `PostUpdate` and this is an `Update` system. A move does not change the
    // size, so there is no oscillation.
    if let Some(size) = measured.filter(|size| size.y > 0.0) {
        return size;
    }
    let lines = text.lines().count().max(1) as f32;
    let longest = text.lines().map(|line| line.chars().count()).max().unwrap_or(0) as f32;
    Vec2::new(longest * spec.font_size * 0.55, spec.font_size * LINE_HEIGHT_FACTOR * lines)
}

/// The room of one readout: the pictures, then the words. A slot with no
/// readout still has one line, so that a conditional one does not move the
/// slots below it. The second value is how far right the words begin.
fn readout_size(key: &HudKey, spec: &HudSlotSpec, readouts: &HudReadouts, measured: Option<Vec2>) -> (Vec2, f32) {
    let readout = readouts.of(key);
    let words = words_size(spec, &readout.map(|readout| readout.text()).unwrap_or_default(), measured);
    let picture = spec.font_size * PICTURE_SIZE;
    match readout {
        Some(readout) => match &readout.figure {
            Some(HudFigure::Pips { of, .. }) => {
                let step = picture * (1.0 + PICTURE_GAP);
                let rows = of.div_ceil(PIPS_IN_A_ROW).max(1);
                (Vec2::new(step * (*of).min(PIPS_IN_A_ROW) as f32, step * rows as f32), 0.0)
            }
            Some(HudFigure::Gauge(_)) => (Vec2::new(words.x.max(gauge_width(spec)), words.y), 0.0),
            _ if readout.icon.is_some() => {
                let before = picture * (1.0 + PICTURE_GAP);
                (Vec2::new(before + words.x, words.y.max(picture)), before)
            }
            _ => (words, 0.0),
        },
        None => (words, 0.0),
    }
}

/// The slot's declared minimum width is the bar's full extent, so a game
/// sizes its gauge by declaring room, not pixels.
fn gauge_width(spec: &HudSlotSpec) -> f32 {
    spec.min_px.x.max(120.0)
}

fn logical_size(computed: &ComputedNode) -> Vec2 {
    computed.size() * computed.inverse_scale_factor()
}

/// Each readout that this declaration can draw: one for each slot, or one for
/// each seat of a slot that the seats differ in.
fn drawn_slots<'a>(active: &'a ActiveHudDeclaration, seats: &HudSeats) -> Vec<(HudKey, &'a HudSlotSpec)> {
    let ordered = active.0.as_ref().map(|declaration| declaration.laid_out()).unwrap_or_default();
    let mut drawn = Vec::new();
    for spec in &ordered {
        if !seats.slots.contains(&spec.id) {
            drawn.push((HudKey::from(spec.id.clone()), *spec));
        }
    }
    for view in &seats.views {
        for spec in ordered.iter().filter(|spec| seats.slots.contains(&spec.id)) {
            drawn.push((HudKey { audience: view.audience, slot: spec.id.clone() }, *spec));
        }
    }
    drawn
}

fn declaration_matches_live_specs<'a>(
    declared: &[(HudKey, &HudSlotSpec)],
    existing: impl Iterator<Item = (&'a HudKey, Option<&'a DeclaredHudSpec>)>,
) -> bool {
    // A node from an older renderer has no cached spec, so rebuild it.
    let collected: Option<Vec<(&HudKey, &HudSlotSpec)>> =
        existing.map(|(key, spec)| Some((key, &spec?.0))).collect();
    let Some(mut live) = collected else { return false };
    let mut wanted: Vec<(&HudKey, &HudSlotSpec)> = declared.iter().map(|(key, spec)| (key, *spec)).collect();
    live.sort_by(|a, b| a.0.cmp(b.0));
    wanted.sort_by(|a, b| a.0.cmp(b.0));
    live == wanted
}

fn select_hud_region(
    presentation: &ResolvedGameplayPresentation,
    spec: &HudSlotSpec,
) -> Option<(SurroundRegion, ScreenRect)> {
    if !presentation.prefers_surround_hud() {
        return None;
    }
    let fits = |rect: &ScreenRect| rect.width() >= spec.min_px.x && rect.height() >= spec.min_px.y;
    std::iter::once(spec.region)
        .chain(
            [
                SurroundRegion::Left,
                SurroundRegion::Right,
                SurroundRegion::Top,
                SurroundRegion::Bottom,
            ]
            .into_iter()
            .filter(|region| *region != spec.region),
        )
        .find_map(|region| {
            presentation
                .hud_region(region)
                .filter(fits)
                .map(|rect| (region, rect))
        })
}

/// Spawn one text node per declared slot, once, while a session owns them.
///
/// Rebuilds from scratch when the active declaration changes, so switching
/// experiences in a shared host never leaves the old game's readouts.
pub fn spawn_declared_hud(
    mut commands: Commands,
    active: Res<ActiveHudDeclaration>,
    seats: Res<HudSeats>,
    active_session: Option<Res<ActiveSessionScope>>,
    fonts: Option<Res<crate::ui_fonts::UiFonts>>,
    existing: Query<(Entity, &DeclaredHudSlot, Option<&DeclaredHudSpec>)>,
    // Every root this pass owns, including sibling gauge roots, so a rebuild
    // removes the whole previous HUD.
    owned: Query<Entity, With<DeclaredHudRoot>>,
) {
    let declared = drawn_slots(&active, &seats);

    if declared.is_empty() {
        for entity in &owned {
            commands.entity(entity).despawn();
        }
        return;
    }

    // Already showing this exact declaration, identity and appearance. An
    // id-only check would miss a restyled slot that kept its id.
    let exact = declaration_matches_live_specs(&declared, existing.iter().map(|(_, slot, spec)| (&slot.0, spec)));
    if exact {
        return;
    }
    for entity in &owned {
        commands.entity(entity).despawn();
    }

    let Some(session_scope) =
        SessionSpawnScope::for_optional_active_session(active_session.as_deref())
    else {
        // A shell host can keep a session for one deferred teardown frame. Do
        // not create gameplay UI without a live session owner.
        return;
    };

    for (key, spec) in declared {
        let [r, g, b, a] = spec.color;
        let font = fonts
            .as_deref()
            .map(|fonts| fonts.text_font(spec.font_size, crate::ui_fonts::UiFontWeight::Semibold))
            .unwrap_or(TextFont {
                font_size: FontSize::Px(spec.font_size),
                ..default()
            });
        commands.spawn_session_scoped(
            session_scope,
            (
                DeclaredHudRoot,
                DeclaredHudBar(key.clone()),
                Node {
                    position_type: PositionType::Absolute,
                    // Under the slot text, across its declared minimum width.
                    left: Val::Px(0.0),
                    top: Val::Px(spec.font_size + 2.0),
                    width: Val::Px(0.0),
                    height: Val::Px(0.0),
                    ..default()
                },
                BackgroundColor(Color::srgba(r, g, b, a)),
                Name::new(format!("Declared HUD gauge ({})", spec.id.as_str())),
            ),
        );
        commands.spawn_session_scoped(
            session_scope,
            (
                DeclaredHudRoot,
                DeclaredHudPictures { key: key.clone(), drawn: None },
                Node { position_type: PositionType::Absolute, flex_wrap: FlexWrap::Wrap, ..default() },
                Name::new(format!("Declared HUD pictures ({})", spec.id.as_str())),
            ),
        );
        if spec.plate {
            commands.spawn_session_scoped(
                session_scope,
                (
                    DeclaredHudRoot,
                    DeclaredHudPlate(key.clone()),
                    Node { position_type: PositionType::Absolute, border_radius: BorderRadius::all(Val::Px(spec.font_size * 0.35)), ..default() },
                    BackgroundColor::default(),
                    crate::themed::Themed::fill(|colors| colors.plate),
                    ZIndex(-1),
                    Visibility::Hidden,
                    Name::new(format!("Declared HUD plate ({})", spec.id.as_str())),
                ),
            );
        }
        // The fighter panel: spawned for every slot, shown only for a slot
        // that publishes a `Standing`. Spawned once with a fixed number of
        // stock icons, hidden per frame, so losing a life does not churn
        // entities. `DeclaredHudRoot`'s retire sweep expects one spawn per
        // declaration.
        commands
            .spawn_session_scoped(
                session_scope,
                (
                    DeclaredHudRoot,
                    DeclaredHudPanel(key.clone()),
                    Node {
                        position_type: PositionType::Absolute,
                        left: Val::Px(OVERLAY_ANCHOR.x),
                        top: Val::Px(OVERLAY_ANCHOR.y),
                        width: Val::Px(PANEL_W),
                        height: Val::Px(PANEL_H),
                        column_gap: Val::Px(PANEL_GAP),
                        border: UiRect::left(Val::Px(PANEL_ACCENT)),
                        ..default()
                    },
                    BackgroundColor::default(),
                    crate::themed::Themed::fill(|colors| colors.plate),
                    BorderColor::all(Color::srgba(r, g, b, a)),
                    UiTransform::default(),
                    // Under the slot's own text, which is a separate root.
                    ZIndex(-1),
                    Visibility::Hidden,
                    Name::new(format!("Declared HUD panel ({})", spec.id.as_str())),
                ),
            )
            .with_children(|panel| {
                panel.spawn((
                    DeclaredHudPortrait(key.clone()),
                    ImageNode::default(),
                    Node {
                        width: Val::Px(PORTRAIT_PX),
                        height: Val::Px(PORTRAIT_PX),
                        ..default()
                    },
                    Visibility::Hidden,
                    Name::new(format!("Declared HUD portrait ({})", spec.id.as_str())),
                ));
                // Beside the portrait: the stock row and the meter, under the
                // percent (the slot's own text node).
                panel.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    justify_content: JustifyContent::FlexEnd,
                    row_gap: Val::Px(METER_GAP),
                    padding: UiRect::bottom(Val::Px(PANEL_GAP)),
                    ..default()
                }).with_children(|panel| {
                panel
                    .spawn((
                        Node {
                            column_gap: Val::Px(STOCK_ICON_GAP),
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        Name::new(format!("Declared HUD stocks ({})", spec.id.as_str())),
                    ))
                    .with_children(|row| {
                        for index in 0..MAX_DRAWN_STOCKS {
                            row.spawn((
                                DeclaredHudStock(key.clone(), index),
                                ImageNode::default(),
                                Node {
                                    width: Val::Px(STOCK_ICON_PX),
                                    height: Val::Px(STOCK_ICON_PX),
                                    ..default()
                                },
                                Visibility::Hidden,
                                Name::new(format!(
                                    "Declared HUD stock {index} ({})",
                                    spec.id.as_str()
                                )),
                            ));
                        }
                        row.spawn((
                            DeclaredHudStockCount(key.clone()),
                            Text::new(String::new()),
                            TextFont {
                                font_size: FontSize::Px(STOCK_ICON_PX),
                                ..default()
                            },
                            TextColor(Color::srgba(r, g, b, a)),
                            Visibility::Hidden,
                            Name::new(format!("Declared HUD stock count ({})", spec.id.as_str())),
                        ));
                    });
                panel
                    .spawn((
                        DeclaredHudMeterTrack(key.clone()),
                        Node {
                            width: Val::Px(METER_W),
                            height: Val::Px(METER_H),
                            ..default()
                        },
                        BackgroundColor::default(),
                        crate::themed::Themed::fill(|colors| colors.meter_empty),
                        Visibility::Hidden,
                        Name::new(format!("Declared HUD meter ({})", spec.id.as_str())),
                    ))
                    .with_children(|track| {
                        track.spawn((
                            DeclaredHudMeterFill(key.clone()),
                            Node {
                                width: Val::Percent(0.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            BackgroundColor::default(),
                            Name::new(format!("Declared HUD meter fill ({})", spec.id.as_str())),
                        ));
                    });
                });
            });
        commands.spawn_session_scoped(
            session_scope,
            (
                DeclaredHudRoot,
                DeclaredHudSlot(key.clone(), spec.font_size),
                DeclaredHudSpec(spec.clone()),
                Text::new(String::new()),
                bevy::text::TextLayout::justify(if spec.centered {
                    bevy::text::Justify::Center
                } else {
                    bevy::text::Justify::Left
                }),
                font,
                TextColor(Color::srgba(r, g, b, a)),
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(OVERLAY_ANCHOR.x),
                    top: Val::Px(OVERLAY_ANCHOR.y),
                    ..default()
                },
                Name::new(format!("Declared HUD slot ({})", spec.id.as_str())),
                // Generic screen occupancy from this node's computed layout: the
                // HUD says what it is, the host derives where it is.
                ScreenOccluder::hud(),
            ),
        );
    }
}

/// Put each readout at its place ([`HudPlace`]): of the strip that the active
/// profile leaves for it, when that is big enough, else over the game, in the
/// view of its audience. Readouts at one place stack.
///
/// [`HudPlace`]: ambition_platformer2d_shared_tangle::gameplay_presentation::HudPlace
pub fn place_declared_hud(
    presentation: Res<ResolvedGameplayPresentation>,
    active: Res<ActiveHudDeclaration>,
    seats: Res<HudSeats>,
    readouts: Res<HudReadouts>,
    mut slots: Query<(&DeclaredHudSlot, &mut Node, Option<&ComputedNode>)>,
    mut plates: Query<(&DeclaredHudPlate, &mut Node, &mut Visibility), Without<DeclaredHudSlot>>,
) {
    // How far each stack reaches: by the strip, or the corner of the view.
    let mut reached: Vec<((Option<SurroundRegion>, [u32; 2], u8), f32)> = Vec::new();
    let gameplay = presentation.gameplay_rect;
    let mut centred_offset: Vec<([u32; 2], f32)> = Vec::new();
    for (key, spec) in drawn_slots(&active, &seats) {
        let Some((_, mut node, computed)) = slots.iter_mut().find(|(slot, ..)| slot.0 == key) else { continue };
        let measured = computed.map(logical_size);
        let (min, max) = view_rect(&presentation, &seats, key.audience);
        let view = [min.x.to_bits(), min.y.to_bits()];
        // A card ignores the strips: it goes over the view.
        if spec.centered {
            let at = centred_offset.iter().position(|(of, _)| *of == view).unwrap_or_else(|| {
                centred_offset.push((view, 0.0));
                centred_offset.len() - 1
            });
            // Span the view and let the text centre itself. `left: 50%` would
            // put the node's left edge at the middle.
            set_px(&mut node.left, min.x);
            set_px(&mut node.width, max.x - min.x);
            set_px(&mut node.top, min.y + (max.y - min.y) * 0.38 + centred_offset[at].1);
            // Cards shown together stack. One that is not up takes no room.
            if readouts.of(&key).is_some() {
                centred_offset[at].1 += readout_size(&key, spec, &readouts, measured).0.y + SLOT_GAP;
            }
            continue;
        }
        let (size, before_words) = readout_size(&key, spec, &readouts, measured);
        // Prefer the declared strip, then any other one that is reserved.
        // Otherwise `Top` readouts find nothing on an ordinary monitor. A view
        // that is not at the start of the screen has no strip of its own.
        let strip = (min == gameplay.min).then(|| select_hud_region(&presentation, spec)).flatten();
        // In a strip that it did not ask for, a slot goes under the others.
        let place = if strip.is_some_and(|(region, _)| region != spec.region) { default() } else { spec.place };
        let stack = (strip.map(|(region, _)| region), view, place as u8);
        let at = reached.iter().position(|(of, _)| *of == stack).unwrap_or_else(|| {
            reached.push((stack, 0.0));
            reached.len() - 1
        });
        let whole = key.audience == HudAudience::Shared && spec.place == default();
        let corner = match strip {
            Some((_, rect)) => place.corner(rect.min, rect.max, size, Vec2::splat(HUD_MARGIN), reached[at].1),
            // The first corner of the whole screen, also with bars beside the game.
            None if whole => OVERLAY_ANCHOR + Vec2::new(0.0, reached[at].1),
            None => place.corner(min, max, size, Vec2::new(OVERLAY_ANCHOR.x, if spec.region == SurroundRegion::Bottom { 18.0 } else { OVERLAY_ANCHOR.y }), reached[at].1),
        };
        reached[at].1 += size.y + SLOT_GAP;
        set_px(&mut node.left, corner.x + before_words);
        set_px(&mut node.top, corner.y);
        if let Some((_, mut plate, mut shown)) = plates.iter_mut().find(|(plate, ..)| plate.0 == key) {
            let words = readouts.of(&key).is_some_and(|readout| !matches!(readout.figure, Some(HudFigure::Pips { .. })) && !readout.text().is_empty());
            shown.set_if_neq(if words { Visibility::Inherited } else { Visibility::Hidden });
            let margin = PLATE_MARGIN * spec.font_size;
            set_px(&mut plate.left, corner.x - margin.x);
            set_px(&mut plate.top, corner.y - margin.y);
            set_px(&mut plate.width, size.x + margin.x * 2.0);
            set_px(&mut plate.height, size.y + margin.y * 2.0);
        }
    }
}

/// The part of the screen that an audience sees.
fn view_rect(presentation: &ResolvedGameplayPresentation, seats: &HudSeats, audience: HudAudience) -> (Vec2, Vec2) {
    let whole = presentation.gameplay_rect;
    match seats.views.iter().find(|view| view.audience == audience) {
        Some(view) => {
            let size = whole.max - whole.min;
            (whole.min + size * view.min, whole.min + size * view.max)
        }
        None => (whole.min, whole.max),
    }
}

/// The pictures of one readout: the one before its words, or a row of them.
/// A sibling root that follows the slot, as [`DeclaredHudBar`] does.
#[derive(Component, Debug)]
pub struct DeclaredHudPictures {
    pub key: HudKey,
    /// What its children show.
    drawn: Option<Pictures>,
}

#[derive(Clone, Debug, PartialEq)]
struct Pictures {
    icon: String,
    full: f32,
    of: u32,
    size: f32,
}

/// Draw the pictures of each readout again when they changed.
pub fn update_declared_hud_pictures(
    mut commands: Commands,
    readouts: Res<HudReadouts>,
    engine: Res<super::pictures::EngineHudPictures>,
    sprite_content: Option<Res<ambition_sprite_sheet::SpriteContent>>,
    asset_server: Option<Res<AssetServer>>,
    mut retained: ResMut<RetainedHudImages>,
    slots: Query<(&DeclaredHudSlot, &DeclaredHudSpec, &Node), Without<DeclaredHudPictures>>,
    mut roots: Query<(Entity, &mut DeclaredHudPictures, &mut Node)>,
) {
    for (root, mut pictures, mut node) in &mut roots {
        let Some((_, spec, slot_node)) = slots.iter().find(|(slot, ..)| slot.0 == pictures.key) else { continue };
        let size = spec.0.font_size * PICTURE_SIZE;
        let wanted = readouts.of(&pictures.key).and_then(|readout| match &readout.figure {
            Some(HudFigure::Pips { icon, full, of }) => Some(Pictures { icon: icon.clone(), full: *full, of: *of, size }),
            _ => readout.icon.clone().map(|icon| Pictures { icon, full: 1.0, of: 1, size }),
        });
        let step = size * (1.0 + PICTURE_GAP);
        let row = matches!(readouts.of(&pictures.key).and_then(|readout| readout.figure.as_ref()), Some(HudFigure::Pips { .. }));
        if let (Val::Px(left), Val::Px(top)) = (slot_node.left, slot_node.top) {
            set_px(&mut node.left, if row { left } else { left - step });
            set_px(&mut node.top, top);
            set_px(&mut node.width, step * PIPS_IN_A_ROW as f32 + 1.0);
        }
        if pictures.drawn == wanted {
            continue;
        }
        pictures.drawn = wanted.clone();
        commands.entity(root).despawn_related::<Children>();
        let Some(wanted) = wanted else { continue };
        let image = engine.get(&wanted.icon).or_else(|| {
            Some(retained.handle(sprite_content.as_deref()?, asset_server.as_deref()?, wanted.icon.clone()))
        });
        let Some(image) = image else { continue };
        let side = Val::Px(size);
        commands.entity(root).with_children(|row| {
            for index in 0..wanted.of {
                let part = (wanted.full - index as f32).clamp(0.0, 1.0);
                let color = if part >= 1.0 { Color::WHITE } else { EMPTY_PICTURE };
                row.spawn((
                    Node { width: side, height: side, margin: UiRect::right(Val::Px(step - size)).with_bottom(Val::Px(step - size)), ..default() },
                    ImageNode { image: image.clone(), color, ..default() },
                ))
                .with_children(|picture| {
                    if part > 0.0 && part < 1.0 {
                        // The filled part, cut at its edge.
                        picture
                            .spawn(Node { width: Val::Px(size * part), height: side, overflow: Overflow::clip(), ..default() })
                            .with_child((
                                Node { width: side, min_width: side, height: side, ..default() },
                                ImageNode::new(image.clone()),
                            ));
                    }
                });
            }
        });
    }
}

/// The gauge bar belonging to one declared slot.
///
/// A sibling root, not a child. It follows the slot's live `Node` every frame
/// (see [`update_declared_hud_gauges`]), because the slot moves between
/// regions when the presentation profile changes. Both sweeps in
/// [`spawn_declared_hud`] key on [`DeclaredHudRoot`].
#[derive(bevy::prelude::Component, Debug)]
pub struct DeclaredHudBar(pub HudKey);

/// Size each slot's gauge from its published fill.
///
/// A slot whose readout has no `fill` collapses to zero size, so a game can
/// publish a gauge conditionally (a boss bar) without a second slot.
pub fn update_declared_hud_gauges(
    readouts: Res<HudReadouts>,
    // The slot's live node, so the bar follows it when `place_declared_hud`
    // moves the slot to another region.
    specs: Query<(&DeclaredHudSlot, &DeclaredHudSpec, &Node), Without<DeclaredHudBar>>,
    mut bars: Query<(&DeclaredHudBar, &mut Node)>,
) {
    for (bar, mut node) in &mut bars {
        let slot = specs.iter().find(|(slot, ..)| slot.0 == bar.0);
        if let Some((_, spec, slot_node)) = slot {
            let left = slot_node.left;
            let text = readouts.of(&bar.0).map(|readout| readout.text()).unwrap_or_default();
            let text_height = if text.is_empty() { -2.0 } else { words_size(&spec.0, &text, None).y };
            let top = match slot_node.top {
                Val::Px(px) => Val::Px(px + text_height + 2.0),
                other => other,
            };
            if node.left != left {
                node.left = left;
            }
            if node.top != top {
                node.top = top;
            }
        }
        let figure = readouts.of(&bar.0).map(|readout| readout.figure.clone());
        let fill = match figure.flatten() {
            Some(HudFigure::Gauge(fill)) => fill,
            // Another figure draws itself. Collapse here so a slot never shows both.
            _ => {
                if node.height != Val::Px(0.0) {
                    node.height = Val::Px(0.0);
                    node.width = Val::Px(0.0);
                }
                continue;
            }
        };
        let full = slot.map_or(120.0, |(_, spec, _)| gauge_width(&spec.0));
        let width = Val::Px(full * fill);
        let height = Val::Px(6.0);
        if node.width != width {
            node.width = width;
        }
        if node.height != height {
            node.height = height;
        }
    }
}

/// Mirror the game's published readouts into the spawned text nodes.
///
/// A slot with no published readout draws an empty string rather than stale
/// text, so a game may publish conditionally without the declaration changing.
pub fn update_declared_hud(
    readouts: Res<HudReadouts>,
    presentation: Option<Res<ResolvedGameplayPresentation>>,
    mut slots: Query<(&DeclaredHudSlot, &DeclaredHudSpec, &mut Text, &mut TextFont, &mut TextColor, &mut UiTransform)>,
) {
    let panel_scale = presentation.map_or(1.0, |presentation| panel_scale(&presentation));
    for (slot, spec, mut text, mut font, mut color, mut transform) in &mut slots {
        let readout = readouts.of(&slot.0);
        // A results card draws its own words (`results_card`).
        let next = readout
            .filter(|readout| readout.results_of().is_none())
            .map(|readout| readout.text())
            .unwrap_or_default();
        if text.0 != next {
            text.0 = next;
        }
        let [r, g, b, a] = spec.0.color;
        let [r, g, b] = readout.and_then(|readout| readout.standing_of()?.tint).unwrap_or([r, g, b]);
        color.set_if_neq(TextColor(Color::srgba(r, g, b, a)));
        // The punch: a readout that was just hit draws bigger for the same beat
        // as the freeze, because both come from the same number.
        //
        // The node is scaled and the font keeps its size. Each new font size makes
        // a glyph atlas that Bevy keeps for the run, and lays the text out again.
        let emphasis = readout
            .and_then(|readout| readout.standing_of())
            .map(|standing| standing.emphasis.clamp(0.0, 1.0))
            .unwrap_or(0.0);
        // A fighter panel scales with the screen, and its percent with it.
        let panelled = readout.is_some_and(|readout| readout.standing_of().is_some());
        let base = slot.1 * if panelled { panel_scale } else { 1.0 };
        let punch = Vec2::splat(1.0 + emphasis * HUD_PUNCH_GAIN);
        if transform.scale != punch {
            transform.scale = punch;
        }
        // Read-compare-write: a `Mut` deref marks the component changed, so the
        // settled case must not touch it. This pass is the only writer of HUD
        // sizes, so every value is a `Px`.
        if !matches!(font.font_size, FontSize::Px(px) if (px - base).abs() <= 0.01) {
            font.font_size = FontSize::Px(base);
        }
    }
}

/// How much bigger a freshly-hit readout draws, at full emphasis.
///
/// A quarter again: the eye catches it during a fight, and the panel
/// still holds the text.
const HUD_PUNCH_GAIN: f32 = 0.25;

// ---------------------------------------------------------------------------
// The fighter panel: a portrait, and beside it the percent, stocks and meter
// ---------------------------------------------------------------------------

/// How many stocks are drawn one-icon-each before it becomes a count.
///
/// A platform fighter draws a row of heads while there are few, and switches
/// to `xN` when counting would take longer than reading a number.
pub const MAX_DRAWN_STOCKS: u32 = 5;

/// How big one fighter panel is, and the pieces in it, on a gameplay rectangle
/// 720 px high. See [`panel_scale`].
const PANEL_W: f32 = 196.0;
const PANEL_H: f32 = 84.0;
const PORTRAIT_PX: f32 = 84.0;
/// The bar at a panel's edge, in the fighter's colour.
const PANEL_ACCENT: f32 = 5.0;
const PANEL_GAP: f32 = 7.0;
/// The face of a fighter that has no stocks left.
const OUT_OF_THE_MATCH: Color = Color::srgba(0.45, 0.45, 0.5, 0.45);
const STOCK_ICON_PX: f32 = 14.0;
const STOCK_ICON_GAP: f32 = 3.0;

/// One fighter panel's root, tagged with the slot it belongs to.
///
/// A sibling root, not a child of the slot's text node, like the gauge bar:
/// the text node moves between regions, and this follows it every frame.
#[derive(Component, Debug)]
pub struct DeclaredHudPanel(pub HudKey);

/// The portrait inside one panel.
#[derive(Component, Debug)]
pub struct DeclaredHudPortrait(pub HudKey);

/// One stock icon inside one panel, by its index in the row.
#[derive(Component, Debug)]
pub struct DeclaredHudStock(pub HudKey, pub u32);

/// The track of a panel's meter (`HudStanding::meter`), shown only when the
/// standing has one.
#[derive(Component, Debug)]
pub struct DeclaredHudMeterTrack(pub HudKey);

/// The filled part of a panel's meter.
#[derive(Component, Debug)]
pub struct DeclaredHudMeterFill(pub HudKey);

const METER_W: f32 = 84.0;
const METER_H: f32 = 5.0;
const METER_GAP: f32 = 5.0;

/// The `xN` beside a single icon, when there are too many to draw.
#[derive(Component, Debug)]
pub struct DeclaredHudStockCount(pub HudKey);

/// Which slots are drawing a fighter panel this frame, in laid-out order.
///
/// The count comes from the readouts, not the declaration. The smash stage
/// declares four slots and a 1v1 publishes two; counting the declaration
/// would space two panels as four and leave gaps.
fn panelled_slots(active: &ActiveHudDeclaration, readouts: &HudReadouts) -> Vec<HudKey> {
    active
        .0
        .as_ref()
        .map(|declaration| declaration.laid_out())
        .unwrap_or_default()
        .into_iter()
        .filter(|spec| {
            readouts
                .get(&spec.id)
                .is_some_and(|readout| readout.standing_of().is_some())
        })
        .map(|spec| spec.id.clone().into())
        .collect()
}

/// How a stock count is DRAWN: how many icons, and the count beside them.
///
/// `(icons, count)`: `count` is `Some(n)` only when there are too many to draw
/// one each; then one icon is drawn and the number says the rest. Zero stocks
/// draw nothing: the fighter is out.
fn drawn_stocks(remaining: u32) -> (u32, Option<u32>) {
    if remaining > MAX_DRAWN_STOCKS {
        (1, Some(remaining))
    } else {
        (remaining, None)
    }
}

/// How much bigger a panel is than its size at 720 px. A small screen keeps the
/// face readable, and a row of four fits a narrow one.
fn panel_scale(presentation: &ResolvedGameplayPresentation) -> f32 {
    let rect = presentation.gameplay_rect;
    (rect.height() / 720.0).clamp(0.7, 1.5).min(rect.width() * 0.96 / (4.0 * PANEL_W)).max(0.1)
}

/// Width occupied by a row of player panels within the available gameplay area.
fn panel_row_span(available: f32, panel_w: f32, count: usize) -> f32 {
    // Based on available width, but never less than the total panel width,
    // so panels do not overlap.
    (available * ROW_FRACTION).max(panel_w * count.max(1) as f32)
}

/// How much of the gameplay width a full panel row uses. It stops short of
/// the edges because a host draws its own buttons in the corners.
const ROW_FRACTION: f32 = 0.72;

/// Where one panel's LEFT edge sits, given its place in the row.
///
/// Centred as a group about `centre_x`, so two panels sit either side of the
/// middle and four spread evenly across it.
fn panel_left(centre_x: f32, available: f32, panel_w: f32, index: usize, count: usize) -> f32 {
    let span = panel_row_span(available, panel_w, count);
    let pitch = span / count.max(1) as f32;
    let first_centre = centre_x - span * 0.5 + pitch * 0.5;
    first_centre + pitch * index as f32 - panel_w * 0.5
}

/// HUD image handles already loaded by this process, kept alive on purpose.
///
/// The HUD holds the only handle to a portrait. Without this cache, the image
/// drops when the entity despawns and every select-screen visit decodes the
/// same portraits again.
///
/// Bounded: one entry per portrait actually shown (~1.3-2.0 MP each), not
/// every baked portrait. A cast-sized set of small images needs no eviction
/// policy, unlike the character sheet table.
#[derive(Resource, Default)]
pub struct RetainedHudImages {
    by_path: bevy::platform::collections::HashMap<String, Handle<Image>>,
    /// Requests answered from the cache, and requests that had to load.
    ///
    /// Cache hits are the signal for this cache: `loads` rising while `hits`
    /// stays flat means the re-decode bug is back.
    served: u64,
    loaded: u64,
}

impl RetainedHudImages {
    /// How many requests were answered without loading, and how many loaded.
    pub fn hits_and_loads(&self) -> (u64, u64) {
        (self.served, self.loaded)
    }

    /// The handle for `path`, loading it once and keeping it thereafter.
    pub(super) fn handle(&mut self, sprite_content: &ambition_sprite_sheet::SpriteContent, asset_server: &AssetServer, path: String) -> Handle<Image> {
        if self.by_path.contains_key(&path) {
            self.served += 1;
        } else {
            self.loaded += 1;
        }
        self.by_path
            .entry(path)
            .or_insert_with_key(|path| {
                // Stamped like every other portrait load, so the ledger records its
                // demand (a bare `load` shows as `demand=unknown`).
                ambition_sprite_sheet::game_assets::load_sheet_image(Some(&sprite_content),
                    asset_server,
                    "portrait",
                    path.clone(),
                )
            })
            .clone()
    }
}

/// Lay the fighter panels out across their region and hang each one's pieces
/// off its slot's live text node.
///
/// Runs after the placer, like the gauges: a panel follows the position that
/// frame settled on.
pub fn update_declared_hud_panels(sprite_content: bevy::prelude::Res<ambition_sprite_sheet::SpriteContent>,
    readouts: Res<HudReadouts>,
    active: Res<ActiveHudDeclaration>,
    presentation: Res<ResolvedGameplayPresentation>,
    asset_server: Res<AssetServer>,
    mut retained_hud_images: ResMut<RetainedHudImages>,
    mut slots: Query<
        (&DeclaredHudSlot, &DeclaredHudSpec, &mut Node),
        (
            Without<DeclaredHudPanel>,
            Without<DeclaredHudPortrait>,
            Without<DeclaredHudStock>,
            Without<DeclaredHudStockCount>,
        ),
    >,
    mut panels: Query<
        (&DeclaredHudPanel, &mut Node, &mut UiTransform, &mut BorderColor, &mut Visibility),
        (
            Without<DeclaredHudPortrait>,
            Without<DeclaredHudStock>,
            Without<DeclaredHudStockCount>,
        ),
    >,
    mut commands: Commands,
    mut portraits: Query<
        (Entity, &DeclaredHudPortrait, &mut ImageNode, &mut Visibility, Option<&CharacterColorShift>),
        (Without<DeclaredHudStock>, Without<DeclaredHudStockCount>),
    >,
    mut stocks: Query<
        (&DeclaredHudStock, &mut ImageNode, &mut Visibility),
        (Without<DeclaredHudPortrait>, Without<DeclaredHudStockCount>),
    >,
    mut counts: Query<(&DeclaredHudStockCount, &mut Text, &mut Visibility)>,
) {
    let panelled = panelled_slots(&active, &readouts);
    let count = panelled.len();
    // The gameplay rectangle's centre, not the window's; they differ under
    // letterboxing.
    let centre_x = presentation.gameplay_rect.min.x + presentation.gameplay_rect.width() * 0.5;

    // ── the panel roots, and the slot text they carry ────────────────────
    let scale = panel_scale(&presentation);
    for (panel, mut node, mut transform, mut accent, mut visibility) in &mut panels {
        let Some(index) = panelled.iter().position(|id| *id == panel.0) else {
            set_hidden(&mut visibility);
            continue;
        };
        set_shown(&mut visibility);
        let panel_w = PANEL_W * scale;
        let left = panel_left(centre_x, presentation.gameplay_rect.width(), panel_w, index, count);
        let top = panel_top(&presentation, PANEL_H * scale);
        // The transform scales about the middle, so the unscaled node goes where
        // its middle is right.
        transform.set_if_neq(UiTransform::from_scale(Vec2::splat(scale)));
        set_px(&mut node.left, left - PANEL_W * (1.0 - scale) * 0.5);
        set_px(&mut node.top, top - PANEL_H * (1.0 - scale) * 0.5);

        // The slot's own text is the percent, beside the portrait. A panelled
        // slot overrides `place_declared_hud`'s position; this is the only place
        // the renderer takes a position back from the stacker.
        let beside = (PANEL_ACCENT + PORTRAIT_PX + PANEL_GAP) * scale;
        for (slot, spec, mut slot_node) in &mut slots {
            if slot.0 != panel.0 {
                continue;
            }
            let [r, g, b, _] = spec.0.color;
            let [r, g, b] = readouts
                .of(&panel.0)
                .and_then(|readout| readout.standing_of()?.tint)
                .unwrap_or([r, g, b]);
            accent.set_if_neq(BorderColor::all(Color::srgb(r, g, b)));
            set_px(&mut slot_node.left, left + beside);
            set_px(&mut slot_node.width, panel_w - beside);
            set_px(&mut slot_node.top, top + 4.0 * scale);
        }
    }

    // ── the portraits ────────────────────────────────────────────────────
    for (node, portrait, mut image, mut visibility, worn_shift) in &mut portraits {
        let standing = readouts
            .of(&portrait.0)
            .and_then(|readout| readout.standing_of());
        match standing.and_then(|standing| standing.portrait.clone()) {
            // No portrait draws nothing, not a blank box (which reads as failed
            // art).
            None => set_hidden(&mut visibility),
            Some(path) => {
                set_shown(&mut visibility);
                // Through the retained cache, so a second visit does not re-decode.
                let handle = retained_hud_images.handle(&sprite_content, &asset_server, path);
                if image.image != handle {
                    image.image = handle;
                }
                // The face out of the page. A portrait sheet holds every clip, so the
                // whole image would squeeze them all into this box. `None` is the whole
                // image, for a single-frame portrait.
                let frame = standing.and_then(|standing| standing.portrait_frame);
                if image.rect != frame {
                    image.rect = frame;
                }
                let out = standing.is_some_and(|standing| standing.started > 0 && standing.remaining == 0);
                let color = if out { OUT_OF_THE_MATCH } else { Color::WHITE };
                if image.color != color {
                    image.color = color;
                }
                let shift = standing.and_then(|standing| standing.portrait_colors).map(|colors| CharacterColorShift {
                    hue_degrees: colors.x,
                    saturation: colors.y,
                    value: colors.z,
                });
                if shift.as_ref() != worn_shift {
                    match shift {
                        Some(shift) => commands.entity(node).insert(shift),
                        None => commands.entity(node).remove::<CharacterColorShift>(),
                    };
                }
            }
        }
    }

    // ── the stock icons, and the count that replaces them ────────────────
    for (stock, mut image, mut visibility) in &mut stocks {
        let standing = readouts
            .of(&stock.0)
            .and_then(|readout| readout.standing_of());
        let Some(standing) = standing else {
            set_hidden(&mut visibility);
            continue;
        };
        let (drawn, _) = drawn_stocks(standing.remaining);
        let Some(path) = standing.stock_icon.clone() else {
            set_hidden(&mut visibility);
            continue;
        };
        if stock.1 >= drawn {
            set_hidden(&mut visibility);
            continue;
        }
        set_shown(&mut visibility);
        // Same cache as the portraits, for the same reason: the HUD holds the
        // only handle.
        let handle = retained_hud_images.handle(&sprite_content, &asset_server, path);
        if image.image != handle {
            image.image = handle;
        }
    }
    for (count_of, mut text, mut visibility) in &mut counts {
        let standing = readouts
            .of(&count_of.0)
            .and_then(|readout| readout.standing_of());
        match standing {
            Some(standing) if drawn_stocks(standing.remaining).1.is_some() => {
                set_shown(&mut visibility);
                let next = format!("x{}", standing.remaining);
                if text.0 != next {
                    text.0 = next;
                }
            }
            _ => set_hidden(&mut visibility),
        }
    }
}


/// Each panel's meter: shown when its standing has one, filled to it, and
/// brighter when full.
pub fn update_declared_hud_meters(
    readouts: Res<HudReadouts>,
    themes: ambition_platformer2d_world::ui_theme::UiThemes,
    mut tracks: Query<(&DeclaredHudMeterTrack, &mut Visibility)>,
    mut fills: Query<(&DeclaredHudMeterFill, &mut Node, &mut BackgroundColor)>,
) {
    let meter_of = |slot: &HudKey| {
        readouts
            .of(slot)
            .and_then(|readout| readout.standing_of())
            .and_then(|standing| standing.meter)
            .map(|fill| if fill.is_finite() { fill.clamp(0.0, 1.0) } else { 0.0 })
    };
    for (track, mut visibility) in &mut tracks {
        if meter_of(&track.0).is_some() {
            set_shown(&mut visibility);
        } else {
            set_hidden(&mut visibility);
        }
    }
    let colors = themes.here().colors;
    for (fill, mut node, mut colour) in &mut fills {
        let Some(level) = meter_of(&fill.0) else {
            continue;
        };
        let width = Val::Percent(level * 100.0);
        if node.width != width {
            node.width = width;
        }
        let next = crate::themed::color(if level >= 1.0 { colors.meter_full } else { colors.meter });
        if colour.0 != next {
            colour.0 = next;
        }
    }
}

/// The top of the panel row, positioned so the WHOLE panel is on screen.
fn panel_top(presentation: &ResolvedGameplayPresentation, height: f32) -> f32 {
    let height = height + HUD_MARGIN;
    match presentation.hud_region(SurroundRegion::Bottom) {
        // The reserved strip, against its top edge, and pulled up if the
        // strip is shorter than the panel, so a thin letterbox clips the
        // background rather than the numbers.
        Some(rect) => rect.min.y.min(rect.max.y - height).max(0.0) + HUD_MARGIN * 0.5,
        // No reserved surround: overlay inside the gameplay rectangle, on its
        // bottom edge.
        None => (presentation.gameplay_rect.max.y - height - HUD_MARGIN).max(0.0),
    }
}

fn set_px(value: &mut Val, px: f32) {
    let next = Val::Px(px);
    if *value != next {
        *value = next;
    }
}

// Generic over the `Mut`, not `&mut Visibility`: a `Mut` coerced to
// `&mut Visibility` at the call is marked changed before the test below runs,
// so every HUD node was changed every frame.
fn set_shown<V: std::ops::DerefMut<Target = Visibility>>(visibility: &mut V) {
    if **visibility != Visibility::Inherited {
        **visibility = Visibility::Inherited;
    }
}

fn set_hidden<V: std::ops::DerefMut<Target = Visibility>>(visibility: &mut V) {
    if **visibility != Visibility::Hidden {
        **visibility = Visibility::Hidden;
    }
}

/// Installs the declared-HUD surface.
///
/// Part of the presentation face, not any one app: a game gets a HUD by
/// declaring one, with no per-game app wiring. A route that declares nothing
/// spawns nothing.
pub struct DeclaredHudPlugin;

impl Plugin for DeclaredHudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ActiveHudDeclaration>()
            .init_resource::<HudReadouts>()
            .init_resource::<HudSeats>()
            .init_resource::<super::pictures::EngineHudPictures>()
            .add_systems(Startup, super::pictures::make_engine_pictures);
        let mut a_hud_is_drawn = bevy_system_sleep::any::<With<DeclaredHudRoot>>();
        let in_use = move |world: &World| {
            world.get_resource::<ActiveHudDeclaration>().is_some_and(|active| !active.slots().is_empty())
                || a_hud_is_drawn(world)
        };
        bevy_system_sleep::sleep_until(app, &[], in_use, |app| {
            app.add_systems(
                Update,
                (
                    spawn_declared_hud,
                    update_declared_hud,
                    // Uses this frame's resolved HUD regions, so a profile that reserves
                    // surround gets the readouts there.
                    place_declared_hud.after(
                        ambition_platformer2d_shared_tangle::gameplay_presentation::GameplayPresentationSet,
                    ),
                    update_declared_hud_pictures.after(place_declared_hud),
                    // After the placer: a gauge follows its slot's position this frame.
                    update_declared_hud_gauges.after(place_declared_hud),
                    // After the placer for the same reason; it also takes the position
                    // back for a panelled slot.
                    update_declared_hud_panels.after(place_declared_hud),
                    update_declared_hud_meters,
                    super::results_card::draw_results_card,
                )
                    .chain()
                    .after(HudValuesSet)
                    .run_if(ambition_platformer2d_shared_tangle::lifecycle::session_world_exists),
            );
        });
        // Outlives any one session, so returning to the select screen does not
        // decode the portraits again.
        app.init_resource::<RetainedHudImages>();
    }
}

#[cfg(test)]
mod punch_tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::gameplay_presentation::HudSlotId;


    use ambition_platformer2d_shared_tangle::gameplay_presentation::{HudReadout, HudStanding};

    fn standing(emphasis: f32) -> HudReadout {
        HudReadout::standing(
            String::new(),
            "88%".to_string(),
            HudStanding {
                portrait: None,
                portrait_frame: None,
                portrait_colors: None,
                tint: None,
                stock_icon: None,
                remaining: 2,
                started: 3,
                emphasis,
                meter: None,
            },
        )
    }

    fn drawn_size(emphasis: f32, frames: usize) -> f32 {
        let mut app = App::new();
        let mut readouts = HudReadouts::default();
        readouts.set(HudSlotId::new("p1"), standing(emphasis));
        app.insert_resource(readouts);
        app.add_systems(Update, update_declared_hud);
        let node = app
            .world_mut()
            .spawn((
                DeclaredHudSlot(HudSlotId::new("p1").into(), 16.0),
                DeclaredHudSpec(HudSlotSpec::new("p1")),
                Text::new(String::new()),
                TextFont {
                    font_size: FontSize::Px(16.0),
                    ..Default::default()
                },
                UiTransform::default(),
            ))
            .id();
        for _ in 0..frames {
            app.update();
        }
        // A punch makes no new font size: each one is a glyph atlas for the run.
        assert_eq!(app.world().get::<TextFont>(node).unwrap().font_size, FontSize::Px(16.0));
        16.0 * app.world().get::<UiTransform>(node).unwrap().scale.x
    }

    /// The punch must not compound.
    ///
    /// A scale of the current size multiplies every frame. A single-tick test
    /// cannot see that, so this one runs sixty ticks.
    #[test]
    fn a_held_punch_does_not_grow_the_readout_every_frame() {
        let one = drawn_size(1.0, 1);
        let sixty = drawn_size(1.0, 60);
        assert!(
            (one - sixty).abs() < 0.01,
            "the readout grew from {one} to {sixty} while the emphasis was held \
             — the scale is compounding on itself"
        );
        assert!(
            (sixty - 16.0 * (1.0 + HUD_PUNCH_GAIN)).abs() < 0.01,
            "a full punch is not the declared size plus the gain: {sixty}"
        );
    }

    /// It returns: with no emphasis, the readout draws at the declared size.
    #[test]
    fn no_emphasis_draws_exactly_the_declared_size() {
        assert!((drawn_size(0.0, 4) - 16.0).abs() < 0.01);
        // Half a punch is half the gain: proportional, not a latch.
        let half = drawn_size(0.5, 2);
        assert!(
            (half - 16.0 * (1.0 + HUD_PUNCH_GAIN * 0.5)).abs() < 0.01,
            "a half punch drew {half}"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambition_platformer2d_shared_tangle::gameplay_presentation::HudSlotId;

    fn score() -> HudKey {
        HudSlotId::new("score").into()
    }
    use ambition_platformer2d_shared_tangle::gameplay_presentation::{
        HudDeclaration, HudLayoutPolicy, HudReadout, NamedScreenRect,
    };

    /// The panels are centred as a group for any player count: two panels sit
    /// either side of the middle, four spread across it. Packing from the left
    /// would put a 1v1 in the corner.
    #[test]
    fn a_panel_row_is_centred_on_the_screen_for_any_player_count() {
        let centre = 640.0;
        for count in 1..=4usize {
            let lefts: Vec<f32> = (0..count)
                .map(|i| panel_left(centre, 1280.0, PANEL_W, i, count))
                .collect();
            let first = lefts[0];
            let last = lefts[count - 1] + PANEL_W;
            let row_centre = (first + last) * 0.5;
            assert!(
                (row_centre - centre).abs() < 0.001,
                "{count} panels centred at {row_centre}, not {centre}: {lefts:?}"
            );
        }
    }

    /// Panels in a row never overlap.
    #[test]
    fn panels_in_a_row_never_overlap() {
        for count in 1..=4usize {
            for index in 1..count {
                let previous = panel_left(640.0, 1280.0, PANEL_W, index - 1, count) + PANEL_W;
                let current = panel_left(640.0, 1280.0, PANEL_W, index, count);
                assert!(
                    current >= previous - 0.001,
                    "panel {index} of {count} starts at {current}, inside the one ending at {previous}"
                );
            }
        }
    }

    /// Few stocks are icons; many are a count. The boundary is tested from both
    /// sides, so the threshold cannot drift by one.
    #[test]
    fn stocks_draw_as_icons_until_there_are_too_many() {
        assert_eq!(
            drawn_stocks(0),
            (0, None),
            "a fighter who is out draws icons"
        );
        assert_eq!(drawn_stocks(1), (1, None));
        assert_eq!(
            drawn_stocks(MAX_DRAWN_STOCKS),
            (MAX_DRAWN_STOCKS, None),
            "the threshold itself still draws one icon each"
        );
        assert_eq!(
            drawn_stocks(MAX_DRAWN_STOCKS + 1),
            (1, Some(MAX_DRAWN_STOCKS + 1)),
            "one past the threshold must collapse to a single icon and a count"
        );
        assert_eq!(drawn_stocks(99), (1, Some(99)));
    }

    #[test]
    fn same_slot_id_with_changed_style_forces_a_rebuild() {
        let old = DeclaredHudSpec(HudSlotSpec::new("score").with_font_size(18.0));
        let new = HudSlotSpec::new("score").with_font_size(30.0);
        assert!(!declaration_matches_live_specs(
            &[(score(), &new)],
            [(&score(), Some(&old))].into_iter()
        ));
    }

    #[test]
    fn a_live_node_without_a_cached_spec_forces_a_rebuild() {
        let spec = HudSlotSpec::new("score");
        assert!(!declaration_matches_live_specs(&[(score(), &spec)], [(&score(), None)].into_iter(),));
    }

    #[test]
    fn an_identical_slot_spec_keeps_the_existing_node() {
        let spec = HudSlotSpec::new("score").with_font_size(18.0);
        let live = DeclaredHudSpec(spec.clone());
        assert!(declaration_matches_live_specs(
            &[(score(), &spec)],
            [(&score(), Some(&live))].into_iter(),
        ));
    }

    /// Rebuilding a declaration leaves exactly one gauge root per slot.
    #[test]
    fn restyling_a_slot_does_not_accumulate_gauge_bars() {
        let mut app = App::new();
        app.insert_resource(ResolvedGameplayPresentation::default());
        app.init_resource::<HudSeats>();
        app.insert_resource(ActiveHudDeclaration(Some(
            HudDeclaration::new().slot(HudSlotSpec::new("health").with_font_size(18.0)),
        )));
        app.add_systems(Update, spawn_declared_hud);
        app.update();

        let bars = |app: &mut App| {
            let world = app.world_mut();
            let mut query = world.query::<&DeclaredHudBar>();
            query.iter(world).count()
        };
        assert_eq!(bars(&mut app), 1, "the first build spawned no gauge at all");

        // Same id, different style: forces a rebuild without a route change.
        for size in [24.0_f32, 30.0, 36.0] {
            *app.world_mut().resource_mut::<ActiveHudDeclaration>() = ActiveHudDeclaration(Some(
                HudDeclaration::new().slot(HudSlotSpec::new("health").with_font_size(size)),
            ));
            app.update();
        }
        assert_eq!(
            bars(&mut app),
            1,
            "three restyles left {} gauge bars for one slot — every rebuild \
             despawned the text and abandoned its bar, and they draw on top of \
             each other",
            bars(&mut app)
        );
    }

    #[test]
    fn slots_falling_back_to_the_same_region_stack_instead_of_overlapping() {
        let mut presentation = ResolvedGameplayPresentation {
            hud: HudLayoutPolicy::PreferSurround,
            ..Default::default()
        };
        presentation.controls.hud = vec![NamedScreenRect {
            region: SurroundRegion::Left,
            rect: ScreenRect::from_min_size(Vec2::ZERO, Vec2::new(200.0, 200.0)),
        }];
        let declaration = HudDeclaration::new()
            .slot(
                HudSlotSpec::new("top_preference")
                    .with_region(SurroundRegion::Top)
                    .with_min_px(Vec2::new(20.0, 20.0)),
            )
            .slot(
                HudSlotSpec::new("bottom_preference")
                    .with_region(SurroundRegion::Bottom)
                    .with_min_px(Vec2::new(20.0, 20.0)),
            );

        let mut app = App::new();
        app.insert_resource(presentation);
        app.init_resource::<HudSeats>();
        app.insert_resource(ActiveHudDeclaration(Some(declaration)));
        app.init_resource::<HudReadouts>();
        app.add_systems(Update, place_declared_hud);
        let top = app
            .world_mut()
            .spawn((
                DeclaredHudSlot(HudSlotId::new("top_preference").into(), 16.0),
                Node::default(),
            ))
            .id();
        let bottom = app
            .world_mut()
            .spawn((
                DeclaredHudSlot(HudSlotId::new("bottom_preference").into(), 16.0),
                Node::default(),
            ))
            .id();

        app.update();
        let top_y = match app.world().get::<Node>(top).expect("top node").top {
            Val::Px(y) => y,
            ref other => panic!("top slot must use a pixel anchor, got {other:?}"),
        };
        let bottom_y = match app.world().get::<Node>(bottom).expect("bottom node").top {
            Val::Px(y) => y,
            ref other => panic!("bottom slot must use a pixel anchor, got {other:?}"),
        };
        assert!(
            bottom_y > top_y,
            "two preferences that fall back to Left must share its stack: {top_y} vs {bottom_y}",
        );
    }

    /// A slot about a body has a readout in the view of each seat, and a slot
    /// of the whole screen has one.
    #[test]
    fn each_seat_has_its_own_readout_in_its_own_view() {
        use ambition_platformer2d_shared_tangle::gameplay_presentation::{HudPlace, HudSeatView};
        let mut presentation = ResolvedGameplayPresentation::default();
        presentation.gameplay_rect = ScreenRect::from_min_size(Vec2::ZERO, Vec2::new(1000.0, 500.0));
        let mut app = App::new();
        app.insert_resource(presentation);
        app.insert_resource(ActiveHudDeclaration(Some(
            HudDeclaration::new().slot(HudSlotSpec::new("hearts").at(HudPlace::TopRight)).slot(HudSlotSpec::new("time").at(HudPlace::Top)),
        )));
        let seat = |seat: u8, left: f32| HudSeatView {
            audience: HudAudience::Seat(seat),
            min: Vec2::new(left, 0.0),
            max: Vec2::new(left + 0.5, 1.0),
        };
        app.insert_resource(HudSeats { views: vec![seat(0, 0.0), seat(1, 0.5)], slots: vec!["hearts".into()] });
        let mut readouts = HudReadouts::default();
        for seat in 0..2 {
            readouts.put(HudKey { audience: HudAudience::Seat(seat), slot: "hearts".into() }, Some(HudReadout::pips("engine.heart", 1.5, 3)));
        }
        app.insert_resource(readouts);
        app.add_systems(Update, (spawn_declared_hud, place_declared_hud).chain());
        app.update();
        app.update();
        let world = app.world_mut();
        let mut placed: Vec<(HudAudience, String, Val)> = world
            .query::<(&DeclaredHudSlot, &Node)>()
            .iter(world)
            .map(|(slot, node)| (slot.0.audience, slot.0.slot.as_str().to_owned(), node.left))
            .collect();
        placed.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
        let lefts: Vec<f32> = placed.iter().map(|(.., left)| match left { Val::Px(px) => *px, _ => f32::NAN }).collect();
        assert_eq!(placed.iter().map(|(audience, slot, _)| (*audience, slot.as_str())).collect::<Vec<_>>(),
            [(HudAudience::Shared, "time"), (HudAudience::Seat(0), "hearts"), (HudAudience::Seat(1), "hearts")]);
        assert!(lefts[1] > 250.0 && lefts[1] < 500.0 && (lefts[2] - lefts[1] - 500.0).abs() < 0.01, "{lefts:?}");
    }

    /// The basic HUD reads over a white sky: a plate covers the coin and its
    /// number, and the row of hearts, which has ink of its own, has none.
    #[test]
    fn a_plate_stands_behind_the_words_and_their_picture() {
        let mut app = App::new();
        app.insert_resource(ResolvedGameplayPresentation::default());
        app.insert_resource(ActiveHudDeclaration(Some(HudDeclaration::basic())));
        app.init_resource::<HudSeats>();
        let mut readouts = HudReadouts::default();
        readouts.put(HudSlotId::new("hearts").into(), Some(HudReadout::pips("engine.heart", 3.0, 3)));
        readouts.put(HudSlotId::new("coins").into(), Some(HudReadout::bare("25").with_icon("engine.coin")));
        app.insert_resource(readouts);
        app.add_systems(Update, (spawn_declared_hud, place_declared_hud).chain());
        app.update();
        app.update();
        let world = app.world_mut();
        let px = |value: &Val| match value { Val::Px(px) => *px, other => panic!("{other:?}") };
        let shown: Vec<(String, f32, f32)> = world
            .query::<(&DeclaredHudPlate, &Node, &Visibility)>()
            .iter(world)
            .filter(|(.., visibility)| **visibility != Visibility::Hidden)
            .map(|(plate, node, _)| (plate.0.slot.as_str().to_owned(), px(&node.left), px(&node.left) + px(&node.width)))
            .collect();
        let words = world.query::<(&DeclaredHudSlot, &Node)>().iter(world).find(|(slot, _)| slot.0.slot.as_str() == "coins").map(|(_, node)| px(&node.left)).unwrap();
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert_eq!(shown[0].0, "coins");
        assert!(shown[0].1 < words - 24.0 * PICTURE_SIZE && shown[0].2 > words, "{shown:?} and the words at {words}");
    }

    /// A slot is as tall as what it published, not one line. Otherwise a
    /// three-line card has the next slot drawn over its second and third lines
    /// (TwinTrack publishes four such slots).
    #[test]
    fn a_multi_line_readout_pushes_the_next_slot_below_all_of_its_lines() {
        const SIZE: f32 = 20.0;
        let declaration = HudDeclaration::new()
            .slot(HudSlotSpec::new("tall").with_font_size(SIZE))
            .slot(HudSlotSpec::new("after").with_font_size(SIZE));

        let mut app = App::new();
        // No reserved surround: both slots use the overlay stack, like an
        // ordinary window.
        app.insert_resource(ResolvedGameplayPresentation::default());
        app.init_resource::<HudSeats>();
        app.insert_resource(ActiveHudDeclaration(Some(declaration)));
        let mut readouts = HudReadouts::default();
        readouts.set("tall", HudReadout::bare("one\ntwo\nthree"));
        app.insert_resource(readouts);
        app.add_systems(Update, place_declared_hud);
        let tall = app
            .world_mut()
            .spawn((
                DeclaredHudSlot(HudSlotId::new("tall").into(), 16.0),
                Node::default(),
            ))
            .id();
        let after = app
            .world_mut()
            .spawn((
                DeclaredHudSlot(HudSlotId::new("after").into(), 16.0),
                Node::default(),
            ))
            .id();
        app.update();

        let y = |entity| match app.world().get::<Node>(entity).expect("node").top {
            Val::Px(y) => y,
            ref other => panic!("expected a pixel anchor, got {other:?}"),
        };
        let gap = y(after) - y(tall);
        assert!(
            gap >= SIZE * 3.0,
            "a three-line card was allotted {gap}px — the next slot is drawn              through its own text",
        );
    }
}

#[cfg(test)]
mod retained_hud_image_tests {
    use super::RetainedHudImages;
    use bevy::prelude::*;

    fn asset_app() -> App {
        let mut app = App::new();
        // `TaskPoolPlugin` first: `AssetServer::load` dispatches onto the IO
        // pool and panics without it.
        app.add_plugins((
            bevy::app::TaskPoolPlugin::default(),
            bevy::asset::AssetPlugin::default(),
        ));
        app.init_asset::<Image>();
        app
    }

    /// The property is retention, not handle identity.
    ///
    /// "Asking twice returns the same handle" cannot fail: `AssetServer::load`
    /// dedupes by path while the asset is alive. The fix is that this map holds
    /// its own strong handle, so the image survives the HUD entity despawning.
    #[test]
    fn the_cache_keeps_a_handle_after_the_caller_drops_theirs() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let app = asset_app();
        let server = app.world().resource::<AssetServer>().clone();
        let mut retained = RetainedHudImages::default();

        let handle = retained.handle(&sprite_content, &server, "sprites/full/noether_portraits.png".to_string());
        let id = handle.id();
        drop(handle);

        let held = retained
            .by_path
            .get("sprites/full/noether_portraits.png")
            .expect("the cache must still hold the portrait after the caller drops it");
        assert_eq!(
            held.id(),
            id,
            "the cache holds a handle to a different asset than it handed out"
        );
    }

    /// Control: two different portraits must not share one entry.
    #[test]
    fn different_portraits_keep_separate_entries() {
    let sprite_content = ambition_sprite_sheet::test_support::shared_sprites();
        let app = asset_app();
        let server = app.world().resource::<AssetServer>().clone();
        let mut retained = RetainedHudImages::default();

        retained.handle(&sprite_content, &server, "sprites/full/noether_portraits.png".to_string());
        retained.handle(&sprite_content, &server, "sprites/full/officer_portraits.png".to_string());
        assert_eq!(retained.by_path.len(), 2, "two portraits shared one entry");
    }
}
